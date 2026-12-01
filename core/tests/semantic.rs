use chronos_core::{indexer::Indexer, semantic::Mode, Archive};
use rusqlite::Connection;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
const PNG: &[u8] = include_bytes!("fixtures/document.png");
fn vector() -> Vec<f32> {
    let mut v = vec![0.; 384];
    v[0] = 1.;
    v
}

#[test]
fn upgrade_a_populated_v1_archive_and_delete_during_indexing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("archive.sqlite3");
    let legacy = Connection::open(&path).unwrap();
    legacy.execute_batch("CREATE TABLE capture(id TEXT PRIMARY KEY,stamp INTEGER NOT NULL,source TEXT NOT NULL,body TEXT NOT NULL,path TEXT NOT NULL,thumb BLOB NOT NULL);
        CREATE VIRTUAL TABLE words USING fts5(body,source,content=capture,content_rowid=rowid);
        INSERT INTO capture VALUES('old',123,'Sample notes','an amber telescope','old.png',X'01');
        INSERT INTO words(rowid,body,source) SELECT rowid,body,source FROM capture;").unwrap();
    drop(legacy);
    std::fs::create_dir(dir.path().join("captures")).unwrap();
    // Use the same UUID naming scheme as the original archive.
    let filename = "67d612b3-9b9c-4780-bc13-68368ff464de.png";
    Connection::open(&path)
        .unwrap()
        .execute("UPDATE capture SET path=?", [filename])
        .unwrap();
    std::fs::write(dir.path().join("captures").join(filename), PNG).unwrap();
    let mut db = Archive::open(dir.path()).unwrap();
    assert_eq!(db.search("telescope", None, None, 0).unwrap()[0].stamp, 123);
    assert_eq!(db.image("old", false).unwrap(), PNG);
    assert_eq!(db.index_counts().unwrap(), (0, 1));
    assert_eq!(db.next_embedding().unwrap().unwrap().0, "old");
    db.put_embedding("old", &vector()).unwrap();
    for mode in [Mode::Semantic, Mode::Hybrid] {
        let hits = db
            .ranked("observatory", mode, &vector(), Some(123), Some(124), 0)
            .unwrap();
        assert_eq!(hits[0].id, "old");
        assert_eq!(hits[0].cosine, Some(1.));
        assert!(db
            .ranked("observatory", mode, &vector(), None, Some(123), 0)
            .unwrap()
            .is_empty());
    }
    db.delete(Some("old")).unwrap();
    db.put_embedding("old", &vector()).unwrap();
    let connection = Connection::open(&path).unwrap();
    assert_eq!(
        connection
            .query_row("SELECT count(*) FROM embedding", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        0
    );
    assert!(db.search("telescope", None, None, 0).unwrap().is_empty());
    assert!(!dir.path().join("captures").join(filename).exists());
    let fresh = db.save(PNG, b"", 125, "Test", "another document").unwrap();
    db.put_embedding(&fresh, &vector()).unwrap();
    db.delete(None).unwrap();
    assert_eq!(
        connection
            .query_row("SELECT count(*) FROM embedding", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        0
    );
}

fn wait_until(mut test: impl FnMut() -> bool) {
    let start = Instant::now();
    while !test() {
        assert!(start.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(15));
    }
}

#[test]
fn missing_model_keeps_keyword_retrieval() {
    let root = tempfile::tempdir().unwrap();
    let archive = Arc::new(Mutex::new(Archive::open(root.path()).unwrap()));
    archive
        .lock()
        .unwrap()
        .save(PNG, b"", 1, "Fixture", "amber telescope")
        .unwrap();
    let index = Indexer::start(archive.clone(), root.path().join("missing"));
    wait_until(|| {
        index
            .status(&archive.lock().unwrap())
            .unwrap()
            .error
            .is_some()
    });
    assert_eq!(
        index
            .search(&archive, "amber", Mode::Hybrid, None, None, 0)
            .unwrap()
            .len(),
        1
    );
    assert!(index
        .search(&archive, "amber", Mode::Semantic, None, None, 0)
        .is_err());
}

#[test]
#[ignore = "requires pinned assets in CHRONOS_TEST_MODEL"]
fn real_model_backfills_and_indexes_new_captures() {
    let root = tempfile::tempdir().unwrap();
    let archive = Arc::new(Mutex::new(Archive::open(root.path()).unwrap()));
    let first = archive
        .lock()
        .unwrap()
        .save(
            PNG,
            b"",
            1,
            "Test",
            "Return damaged merchandise for reimbursement.",
        )
        .unwrap();
    let index = Indexer::start(
        archive.clone(),
        std::env::var_os("CHRONOS_TEST_MODEL")
            .expect("model directory")
            .into(),
    );
    wait_until(|| index.status(&archive.lock().unwrap()).unwrap().indexed == 1);
    let second = archive
        .lock()
        .unwrap()
        .save(
            PNG,
            b"",
            2,
            "Test",
            "Practice scales and chords on a grand piano.",
        )
        .unwrap();
    index.notify();
    wait_until(|| index.status(&archive.lock().unwrap()).unwrap().indexed == 2);
    assert!(index
        .search(&archive, "money back", Mode::Keyword, None, None, 0)
        .unwrap()
        .is_empty());
    for mode in [Mode::Semantic, Mode::Hybrid] {
        assert_eq!(
            index
                .search(&archive, "money back", mode, None, None, 0)
                .unwrap()[0]
                .id,
            first
        );
        assert_eq!(
            index
                .search(
                    &archive,
                    "playing a musical instrument",
                    mode,
                    None,
                    None,
                    0
                )
                .unwrap()[0]
                .id,
            second
        );
    }
    archive.lock().unwrap().delete(None).unwrap();
    assert!(index
        .search(&archive, "refund", Mode::Hybrid, None, None, 0)
        .unwrap()
        .is_empty());
}

#[test]
fn late_inference_result_cannot_restore_deleted_history() {
    // Pause a test encoder after it has fetched OCR, before returning its vector.
    // Use the same pending read and conditional write as the background worker.
    for erase_all in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let archive = Arc::new(Mutex::new(Archive::open(root.path()).unwrap()));
        let id = archive
            .lock()
            .unwrap()
            .save(PNG, b"", 1, "Synthetic", "amber telescope")
            .unwrap();
        let worker_db = archive.clone();
        let (entered, started) = std::sync::mpsc::sync_channel(0);
        let (resume, gate) = std::sync::mpsc::sync_channel(0);
        let worker = std::thread::spawn(move || {
            let (pending_id, text) = worker_db.lock().unwrap().next_embedding().unwrap().unwrap();
            assert_eq!(text, "amber telescope");
            entered.send(()).unwrap();
            gate.recv().unwrap();
            worker_db
                .lock()
                .unwrap()
                .put_embedding(&pending_id, &vector())
                .unwrap();
        });
        started.recv_timeout(Duration::from_secs(10)).unwrap();
        archive
            .lock()
            .unwrap()
            .delete(if erase_all { None } else { Some(&id) })
            .unwrap();
        resume.send(()).unwrap();
        worker.join().unwrap();
        let db = archive.lock().unwrap();
        assert_eq!(db.count().unwrap(), 0);
        assert!(db.search("telescope", None, None, 0).unwrap().is_empty());
        assert!(db.image(&id, false).is_err());
        let raw = Connection::open(root.path().join("archive.sqlite3")).unwrap();
        assert_eq!(
            raw.query_row("SELECT count(*) FROM embedding", [], |r| r.get::<_, u64>(0))
                .unwrap(),
            0
        );
    }
}

#[test]
fn late_passage_wins_once_and_old_vector_is_pending() {
    let root = tempfile::tempdir().unwrap();
    let mut archive = Archive::open(root.path()).unwrap();
    let id = archive
        .save(PNG, b"", 1, "Fixture", "Header\n\nCooling fan replacement")
        .unwrap();
    let sql = Connection::open(root.path().join("archive.sqlite3")).unwrap();
    sql.execute(
        "INSERT INTO embedding VALUES(?,?,?)",
        rusqlite::params![id, "minilm-l6-v2-afdb6f1a-mean256-v1", vec![0u8; 1536]],
    )
    .unwrap();
    assert!(archive.next_embedding().unwrap().is_some());
    let mut first = vector();
    first[0] = 0.5;
    first.extend(vector());
    archive.put_embedding(&id, &first).unwrap();
    let hits = archive
        .ranked("overheating", Mode::Semantic, &vector(), None, None, 0)
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].snippet, "Cooling fan replacement");
    archive.delete(Some(&id)).unwrap();
    assert!(archive
        .ranked("heat", Mode::Semantic, &vector(), None, None, 0)
        .unwrap()
        .is_empty());
}
