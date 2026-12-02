use super::{Archive, Hit};
use anyhow::{ensure, Context, Result};
use ort::{session::Session, value::Tensor};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path};
use tokenizers::{Tokenizer, TruncationParams};

pub const MODEL: &str = "minilm-l6-v2-afdb6f1a-passages-v2";
const DIM: usize = 384;
const DEPTH: usize = 200;
const MIN_COSINE: f32 = 0.26;
const RRF_K: usize = 20;
#[derive(Default)]
struct Candidate {
    rank_score: f32,
    cosine: Option<f32>,
    keyword_hit: Option<Hit>,
    passage: usize,
}

pub fn passages(text: &str) -> Vec<String> {
    let mut output = Vec::new();
    for paragraph in text.split("\n\n") {
        let words: Vec<_> = paragraph.split_whitespace().collect();
        for chunk in words.chunks(64) {
            let passage = chunk.join(" ");
            if !passage.is_empty() && output.last() != Some(&passage) {
                output.push(passage);
            }
        }
    }
    // Sparse OCR sometimes reports each menu item as a paragraph. Keep context
    // around those fragments instead of allocating a vector for every label.
    if output.len() > 16 {
        let mut grouped = Vec::new();
        let mut block = String::new();
        let mut size = 0;
        for part in output {
            let words = part.split_whitespace().count();
            if size > 0 && size + words > 40 {
                grouped.push(std::mem::take(&mut block));
                size = 0;
            }
            if size > 0 {
                block.push(' ');
            }
            block.push_str(&part);
            size += words;
        }
        if size > 0 {
            grouped.push(block);
        }
        return grouped;
    }
    output
}

pub struct Encoder {
    tokenizer: Tokenizer,
    session: Session,
}
impl Encoder {
    pub fn open(dir: &Path) -> Result<Self> {
        let runtime = dir.join(if cfg!(windows) {
            "onnxruntime.dll"
        } else {
            "libonnxruntime.so.1.22.1"
        });
        ensure!(
            runtime.is_file(),
            "Local ONNX Runtime is missing. Extract the complete portable ZIP and restart."
        );
        ort::init_from(runtime.canonicalize()?.to_string_lossy())
            .with_telemetry(false)
            .commit()?;
        let mut tokenizer =
            Tokenizer::from_file(dir.join("tokenizer.json")).map_err(anyhow::Error::msg)?;
        tokenizer.with_padding(None);
        tokenizer
            .with_truncation(Some(TruncationParams {
                max_length: 256,
                ..Default::default()
            }))
            .map_err(anyhow::Error::msg)?;
        let session = Session::builder()?
            .with_intra_threads(2)?
            .with_inter_threads(1)?
            .commit_from_file(dir.join("model.onnx"))?;
        Ok(Self { tokenizer, session })
    }

    pub fn encode_document(&mut self, text: &str) -> Result<Vec<f32>> {
        let mut vectors = Vec::new();
        for passage in passages(text) {
            vectors.extend(self.encode(&passage)?);
        }
        Ok(vectors)
    }

    pub fn encode(&mut self, text: &str) -> Result<Vec<f32>> {
        let tokens = self
            .tokenizer
            .encode(text, true)
            .map_err(anyhow::Error::msg)?;
        let ids = tokens
            .get_ids()
            .iter()
            .map(|&n| i64::from(n))
            .collect::<Vec<_>>();
        let shape = [1, ids.len()];
        let outputs = self.session.run(ort::inputs! {
            "input_ids" => Tensor::from_array((shape, ids))?,
            "token_type_ids" => Tensor::from_array((shape, vec![0i64;shape[1]]))?,
            "attention_mask" => Tensor::from_array((shape, vec![1i64;shape[1]]))?
        })?;
        let output = outputs
            .get("last_hidden_state")
            .context("Unexpected MiniLM output")?;
        let (dims, values) = output.try_extract_tensor::<f32>()?;
        ensure!(
            dims.as_ref() == [1, shape[1] as i64, DIM as i64],
            "Unexpected MiniLM dimensions"
        );
        // Single input without padding. L2 normalization cancels the mean divisor.
        let mut vector = vec![0.0; DIM];
        for token in values.chunks_exact(DIM) {
            for (sum, value) in vector.iter_mut().zip(token) {
                *sum += value;
            }
        }
        let norm = vector.iter().map(|n| n * n).sum::<f32>().sqrt();
        ensure!(norm.is_finite() && norm > 0.0, "Invalid MiniLM embedding");
        vector.iter_mut().for_each(|n| *n /= norm);
        Ok(vector)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Keyword,
    Semantic,
    Hybrid,
}

impl Archive {
    pub fn index_counts(&self) -> Result<(u64, u64)> {
        Ok(self.db.query_row("SELECT count(e.capture_id),count(*) FROM capture c LEFT JOIN embedding e ON e.capture_id=c.id AND e.model=? WHERE length(trim(c.body))>0",[MODEL],|r| Ok((r.get(0)?,r.get(1)?)))?)
    }

    pub fn next_embedding(&self) -> Result<Option<(String, String)>> {
        Ok(self
            .pending_before(i64::MAX)?
            .map(|(_, id, text)| (id, text)))
    }

    pub(crate) fn pending_before(&self, upper_rowid: i64) -> Result<Option<(i64, String, String)>> {
        Ok(self
            .db
            .query_row(
                "SELECT c.rowid,c.id,c.body FROM capture c
             LEFT JOIN embedding e ON e.capture_id=c.id AND e.model=?1
             WHERE c.rowid<=?2 AND e.capture_id IS NULL AND length(trim(c.body))>0
             ORDER BY c.rowid DESC LIMIT 1",
                params![MODEL, upper_rowid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?)
    }

    pub fn put_embedding(&self, id: &str, vector: &[f32]) -> Result<()> {
        ensure!(
            !vector.is_empty() && vector.len() % DIM == 0 && vector.iter().all(|n| n.is_finite()),
            "Invalid vector"
        );
        let bytes: Vec<u8> = vector.iter().flat_map(|n| n.to_le_bytes()).collect();
        // A deletion during inference wins, even if the worker finishes later.
        self.db.execute(
            "INSERT OR REPLACE INTO embedding SELECT id,?2,?3 FROM capture WHERE id=?1",
            params![id, MODEL, bytes],
        )?;
        Ok(())
    }

    pub fn ranked(
        &self,
        query: &str,
        mode: Mode,
        vector: &[f32],
        start: Option<i64>,
        end: Option<i64>,
        offset: u32,
    ) -> Result<Vec<Hit>> {
        if mode == Mode::Keyword || query.trim().is_empty() {
            return self.search(query, start, end, offset);
        }
        ensure!(vector.len() == DIM, "Query vector unavailable");
        let mut statement=self.db.prepare("SELECT c.id,e.vector FROM embedding e JOIN capture c ON c.id=e.capture_id WHERE e.model=?1 AND (?2 IS NULL OR c.stamp>=?2) AND (?3 IS NULL OR c.stamp<?3)")?;
        let mut rows = statement.query(params![MODEL, start, end])?;
        let mut neighbors = Vec::new();
        while let Some(row) = rows.next()? {
            let bytes = row.get_ref(1)?.as_blob()?;
            ensure!(
                !bytes.is_empty() && bytes.len() % (4 * DIM) == 0,
                "Invalid saved vector length"
            );
            let (passage, score) = bytes
                .chunks_exact(4 * DIM)
                .enumerate()
                .map(|(i, bytes)| {
                    let score = vector
                        .iter()
                        .zip(bytes.chunks_exact(4))
                        .map(|(q, b)| q * f32::from_le_bytes(b.try_into().unwrap()))
                        .sum::<f32>();
                    (i, score)
                })
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            if score >= MIN_COSINE {
                neighbors.push((row.get::<_, String>(0)?, score.clamp(-1.0, 1.0), passage));
            }
        }
        neighbors.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let mut candidates = HashMap::new();
        for (i, (id, cosine, passage)) in neighbors.into_iter().take(DEPTH).enumerate() {
            candidates.insert(
                id,
                Candidate {
                    rank_score: 1.0 / (RRF_K + i + 1) as f32,
                    cosine: Some(cosine),
                    keyword_hit: None,
                    passage,
                },
            );
        }
        if mode == Mode::Hybrid {
            for (i, hit) in self
                .keyword_page(query, start, end, 0, DEPTH as u32)?
                .into_iter()
                .enumerate()
            {
                let entry = candidates.entry(hit.id.clone()).or_default();
                entry.rank_score += 1.25 / (RRF_K + i + 1) as f32;
                entry.keyword_hit = Some(hit);
            }
        }
        let mut ranked: Vec<_> = candidates.into_iter().collect();
        ranked.sort_unstable_by(|a, b| {
            b.1.rank_score
                .total_cmp(&a.1.rank_score)
                .then_with(|| a.0.cmp(&b.0))
        });
        let mut detail = self
            .db
            .prepare("SELECT stamp,source,body FROM capture WHERE id=?")?;
        ranked
            .into_iter()
            .skip(offset as usize)
            .take(25)
            .map(|(id, candidate)| {
                let mut hit = match candidate.keyword_hit {
                    Some(hit) => hit,
                    None => detail.query_row([&id], |r| {
                        Ok(Hit {
                            id: id.clone(),
                            stamp: r.get(0)?,
                            source: r.get(1)?,
                            preview: r.get::<_, String>(2)?.chars().take(600).collect(),
                            snippet: passages(&r.get::<_, String>(2)?)
                                .into_iter()
                                .nth(candidate.passage)
                                .unwrap_or_default(),
                            cosine: None,
                        })
                    })?,
                };
                hit.cosine = candidate.cosine;
                Ok(hit)
            })
            .collect()
    }
}
