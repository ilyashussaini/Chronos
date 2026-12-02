pub mod capture;
pub mod indexer;
pub mod semantic;
use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::{
    collections::HashSet,
    fs,
    io::{Seek, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use uuid::Uuid;

pub struct Archive {
    db: Connection,
    images: PathBuf,
    _lock: fs::File,
}

#[derive(Serialize, Debug)]
pub struct Hit {
    pub id: String,
    pub stamp: i64,
    pub source: String,
    pub snippet: String,
    pub preview: String,
    pub cosine: Option<f32>,
}

impl Archive {
    pub fn open(root: &Path) -> Result<Self> {
        let images = root.join("captures");
        fs::create_dir_all(&images)?;
        let lock = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("archive.lock"))?;
        fs2::FileExt::try_lock_exclusive(&lock)
            .context("The archive is in use by another Chronos process")?;
        let db = Connection::open(root.join("archive.sqlite3"))?;
        db.execute_batch("PRAGMA secure_delete=ON; PRAGMA foreign_keys=ON;
            CREATE TABLE IF NOT EXISTS capture (
              id TEXT PRIMARY KEY, stamp INTEGER NOT NULL, source TEXT NOT NULL,
              body TEXT NOT NULL, path TEXT NOT NULL, thumb BLOB NOT NULL);
            CREATE TABLE IF NOT EXISTS embedding (
              capture_id TEXT PRIMARY KEY REFERENCES capture(id) ON DELETE CASCADE,
              model TEXT NOT NULL, vector BLOB NOT NULL);
            CREATE TRIGGER IF NOT EXISTS remove_embedding AFTER DELETE ON capture BEGIN
              DELETE FROM embedding WHERE capture_id=old.id; END;
            CREATE TABLE IF NOT EXISTS capture_stats (key INTEGER PRIMARY KEY CHECK(key=1), attempted INTEGER NOT NULL, saved INTEGER NOT NULL, skipped INTEGER NOT NULL);
            INSERT OR IGNORE INTO capture_stats VALUES(1,0,0,0);
            CREATE TRIGGER IF NOT EXISTS count_saved AFTER INSERT ON capture BEGIN UPDATE capture_stats SET saved=saved+1; END;
            CREATE INDEX IF NOT EXISTS by_time ON capture(stamp DESC);
            CREATE VIRTUAL TABLE IF NOT EXISTS words USING fts5(body,source,content=capture,content_rowid=rowid);
            CREATE TRIGGER IF NOT EXISTS add_words AFTER INSERT ON capture BEGIN
              INSERT INTO words(rowid,body,source) VALUES(new.rowid,new.body,new.source); END;
            CREATE TRIGGER IF NOT EXISTS remove_words AFTER DELETE ON capture BEGIN
              INSERT INTO words(words,rowid,body,source) VALUES('delete',old.rowid,old.body,old.source); END;
            INSERT INTO words(words,rank) VALUES('secure-delete',1);")?;
        let archive = Self {
            db,
            images,
            _lock: lock,
        };
        archive.cleanup()?;
        Ok(archive)
    }

    // A crash between a file operation and SQLite commit can leave an orphan.
    // Only this app's UUID-named files are eligible for reconciliation.
    fn cleanup(&self) -> Result<()> {
        let mut stmt = self.db.prepare("SELECT path FROM capture")?;
        let live = stmt
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<HashSet<String>>>()?;
        for entry in fs::read_dir(&self.images)? {
            let p = entry?.path();
            if matches!(p.extension().and_then(|s| s.to_str()), Some("png" | "webp"))
                && p.file_stem()
                    .and_then(|s| s.to_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .is_some()
                && !live.contains(p.file_name().unwrap().to_string_lossy().as_ref())
            {
                fs::remove_file(p)?;
            }
        }
        Ok(())
    }

    pub fn save(
        &mut self,
        png: &[u8],
        thumb: &[u8],
        stamp: i64,
        source: &str,
        body: &str,
    ) -> Result<String> {
        let id = Uuid::new_v4().to_string();
        let ext = if png.starts_with(b"RIFF") {
            "webp"
        } else {
            "png"
        };
        let name = format!("{id}.{ext}");
        let path = self.images.join(&name);
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)?;
        let result = (|| -> Result<()> {
            file.write_all(png)?;
            file.sync_all()?;
            self.db.execute(
                "INSERT INTO capture VALUES(?,?,?,?,?,?)",
                params![id, stamp, source, body, name, thumb],
            )?;
            Ok(())
        })();
        drop(file);
        if let Err(e) = result {
            fs::remove_file(path)?;
            return Err(e);
        }
        Ok(id)
    }

    pub fn search(
        &self,
        query: &str,
        start: Option<i64>,
        end: Option<i64>,
        offset: u32,
    ) -> Result<Vec<Hit>> {
        self.keyword_page(query, start, end, offset, 25)
    }

    fn keyword_page(
        &self,
        query: &str,
        start: Option<i64>,
        end: Option<i64>,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<Hit>> {
        // Quote user terms individually so punctuation and FTS operators are literal input.
        let terms = query
            .split_whitespace()
            .take(32)
            .map(|w| format!("\"{}\"", w.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(" AND ");
        let (from, excerpt, condition, order) = if terms.is_empty() {
            ("capture", "substr(body,1,180)", "?1=''", "stamp DESC,id")
        } else {
            (
                "words JOIN capture ON capture.rowid=words.rowid",
                "snippet(words,0,'','',' … ',24)",
                "words MATCH ?1",
                "bm25(words),stamp DESC,id",
            )
        };
        let sql = format!("SELECT id,stamp,capture.source,{excerpt},substr(capture.body,1,600) FROM {from} WHERE {condition}
          AND (?2 IS NULL OR stamp>=?2) AND (?3 IS NULL OR stamp<?3) ORDER BY {order} LIMIT ?5 OFFSET ?4");
        let mut stmt = self.db.prepare(&sql)?;
        let rows = stmt.query_map(params![terms, start, end, offset, limit], |r| {
            Ok(Hit {
                id: r.get(0)?,
                stamp: r.get(1)?,
                source: r.get(2)?,
                snippet: r.get(3)?,
                preview: r.get(4)?,
                cosine: None,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn count(&self) -> Result<u64> {
        Ok(self
            .db
            .query_row("SELECT count(*) FROM capture", [], |r| r.get(0))?)
    }

    pub fn image(&self, id: &str, small: bool) -> Result<Vec<u8>> {
        if small {
            return Ok(self
                .db
                .query_row("SELECT thumb FROM capture WHERE id=?", [id], |r| r.get(0))?);
        }
        let path: String = self
            .db
            .query_row("SELECT path FROM capture WHERE id=?", [id], |r| r.get(0))?;
        Ok(fs::read(self.images.join(path))?)
    }

    pub fn reference_frame(
        &self,
        last: Option<&(String, String)>,
        stream: &str,
    ) -> Option<Vec<u8>> {
        last.filter(|(previous, _)| previous == stream)
            .and_then(|(_, id)| self.image(id, false).ok())
    }
    pub fn attempt(&self) -> Result<()> {
        self.db
            .execute("UPDATE capture_stats SET attempted=attempted+1", [])?;
        Ok(())
    }
    pub fn skip(&self) -> Result<()> {
        self.db
            .execute("UPDATE capture_stats SET skipped=skipped+1", [])?;
        Ok(())
    }
    pub fn storage_stats(&self) -> Result<(u64, u64, u64, u64)> {
        let (attempted, saved, skipped) = self.db.query_row(
            "SELECT attempted,saved,skipped FROM capture_stats",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let mut bytes = self
            .images
            .parent()
            .unwrap()
            .join("archive.sqlite3")
            .metadata()?
            .len();
        for file in fs::read_dir(&self.images)? {
            bytes += file?.metadata()?.len();
        }
        Ok((attempted, saved, skipped, bytes))
    }
    pub fn delete(&mut self, id: Option<&str>) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM capture WHERE ?1 IS NULL OR id=?1", [id])?;
        if id.is_none() {
            tx.execute("UPDATE capture_stats SET attempted=0,saved=0,skipped=0", [])?;
        }
        tx.commit()?;
        self.cleanup().context(
            "Index updated. Could not remove all image files. Retry deletion or reopen Chronos",
        )?;
        Ok(())
    }
}

fn tesseract() -> Result<Command> {
    #[cfg(windows)]
    let bin = std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .map(|p| p.join("Tesseract-OCR/tesseract.exe"))
        .filter(|p| p.is_file())
        .or_else(|| {
            let path = std::env::var_os("PATH")?;
            std::env::split_paths(&path)
                .filter(|dir| dir.is_absolute())
                .map(|dir| dir.join("tesseract.exe"))
                .find(|p| p.is_file())
        })
        .context("Install Tesseract OCR with English language data and restart Chronos")?;
    #[cfg(not(windows))]
    let bin = PathBuf::from("tesseract");
    #[allow(unused_mut)]
    let mut command = Command::new(bin);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    Ok(command)
}

pub fn check_ocr() -> Result<()> {
    let out = tesseract()?
        .arg("--list-langs")
        .output()
        .context("Install Tesseract OCR with English language data and restart Chronos")?;
    if !out.status.success()
        || !String::from_utf8_lossy(&out.stdout)
            .lines()
            .any(|l| l.trim() == "eng")
    {
        bail!("Tesseract English language data is unavailable");
    }
    Ok(())
}

pub fn recognize(png: &[u8]) -> Result<String> {
    let mut input = tempfile::tempfile()?;
    input.write_all(png)?;
    input.rewind()?;
    let out = tesseract()?
        .args(["stdin", "stdout", "-l", "eng", "--psm", "11"])
        .stdin(Stdio::from(input))
        .output()
        .context("Could not start local Tesseract OCR")?;
    if !out.status.success() {
        bail!("Tesseract could not read this frame. Check the installation and English language data.");
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
