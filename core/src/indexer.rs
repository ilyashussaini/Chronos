// The archive lock is released during inference. A bounded wake channel coalesces
// capture bursts; SQLite is the durable work queue, including after a restart.
use crate::{
    semantic::{Encoder, Mode},
    Archive, Hit,
};
use anyhow::{anyhow, Context, Result};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
    thread,
};

#[derive(Clone, Serialize)]
pub struct IndexStatus {
    pub ready: bool,
    pub error: Option<String>,
    pub indexed: u64,
    pub total: u64,
}
struct Engine {
    model: Mutex<Option<Encoder>>,
    state: Mutex<(bool, Option<String>)>,
}
#[derive(Clone)]
pub struct Indexer {
    engine: Arc<Engine>,
    wake: mpsc::SyncSender<()>,
}
impl Indexer {
    pub fn start(archive: Arc<Mutex<Archive>>, directory: PathBuf) -> Self {
        let engine = Arc::new(Engine {
            model: Mutex::new(None),
            state: Mutex::new((false, None)),
        });
        let (wake, events) = mpsc::sync_channel(1);
        let inner = engine.clone();
        thread::spawn(move || {
            let run = || -> Result<()> {
                let mut model = Encoder::open(&directory)?;
                model.encode("local index ready")?;
                *inner.model.lock().unwrap() = Some(model);
                *inner.state.lock().unwrap() = (true, None);
                let mut upper_rowid = i64::MAX;
                loop {
                    let next = archive.lock().unwrap().pending_before(upper_rowid)?;
                    if let Some((rowid, id, text)) = next {
                        upper_rowid = rowid.saturating_sub(1);
                        let vector = inner
                            .model
                            .lock()
                            .unwrap()
                            .as_mut()
                            .unwrap()
                            .encode_document(&text)?;
                        archive.lock().unwrap().put_embedding(&id, &vector)?;
                    } else {
                        if events.recv().is_err() {
                            break;
                        }
                        upper_rowid = i64::MAX;
                    }
                }
                Ok(())
            };
            // Dynamic runtime loading may panic when a native dependency is missing.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
                .unwrap_or_else(|_| {
                    Err(anyhow!(
                        "Local inference runtime could not start or continue."
                    ))
                });
            if let Err(e) = result {
                *inner.state.lock().unwrap() = (false, Some(format!("{e:#}")));
            }
        });
        Self { engine, wake }
    }

    pub fn notify(&self) {
        let _ = self.wake.try_send(());
    }

    pub fn status(&self, archive: &Archive) -> Result<IndexStatus> {
        let (indexed, total) = archive.index_counts()?;
        let (ready, error) = self.engine.state.lock().unwrap().clone();
        Ok(IndexStatus {
            ready,
            error,
            indexed,
            total,
        })
    }

    pub fn search(
        &self,
        archive: &Mutex<Archive>,
        query: &str,
        mode: Mode,
        start: Option<i64>,
        end: Option<i64>,
        offset: u32,
    ) -> Result<Vec<Hit>> {
        let mut mode = mode;
        let mut vector = Vec::new();
        if mode != Mode::Keyword && !query.trim().is_empty() {
            if !self.engine.state.lock().unwrap().0 {
                anyhow::ensure!(mode == Mode::Hybrid, "Local semantic index is unavailable");
                mode = Mode::Keyword;
            } else {
                let mut model = self
                    .engine
                    .model
                    .lock()
                    .map_err(|_| anyhow!("Local model is unavailable"))?;
                vector = model
                    .as_mut()
                    .context("Model is loading")?
                    .encode(query)
                    .inspect_err(|e| {
                        *self.engine.state.lock().unwrap() = (false, Some(e.to_string()));
                    })?;
            }
        }
        archive
            .lock()
            .map_err(|_| anyhow!("Archive unavailable"))?
            .ranked(query, mode, &vector, start, end, offset)
    }
}
