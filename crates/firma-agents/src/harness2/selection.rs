//! Anonymized candidate selection and experience-reflection parsing for Harness².
//!
//! Pure-Rust port of `google-research/harness2` `harness2/core/selection.py`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::harness2::library::ExperienceRecord;
use crate::harness2::recursion::RecursionMode;

/// Outcome of selecting among anonymized candidate final outputs.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Selection {
    pub task_id: String,
    pub mode: String,
    pub k: usize,
    pub chosen_id: String,
    pub chosen_label: String,
    pub chosen_run_id: String,
    pub chosen_is_base: bool,
    pub why: String,
    pub id_map: BTreeMap<String, String>,
    pub dropped: Vec<String>,
    pub n_candidates: usize,
    pub ok: bool,
    pub fallback: bool,
    pub error: String,
    pub usd: f64,
    pub experience: Option<ExperienceRecord>,
    pub trivial: bool,
    pub evidence: String,
}

/// Convert 0-based index into spreadsheet-style anonymized IDs (`A..Z, AA..AZ, ...`).
pub fn anon_id(index: usize) -> String {
    let mut out = Vec::new();
    let mut n = index + 1;
    while n > 0 {
        let rem = (n - 1) % 26;
        n = (n - 1) / 26;
        out.push((b'A' + rem as u8) as char);
    }
    out.into_iter().rev().collect()
}

/// Deterministic FNV-1a 64-bit hash + SplitMix64 PRNG so no external crypto/rand crate is needed.
fn seed_from_key(key: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in key.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn next_u64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

/// Assign stable, deterministically shuffled anonymous IDs (`anon_id -> label`).
pub fn assign_ids(labels: &[String], task_id: &str, k: usize, mode: &str) -> BTreeMap<String, String> {
    let mut ordered = labels.to_vec();
    ordered.sort();
    let mut rng = seed_from_key(&format!("{task_id}|{k}|{mode}"));
    if ordered.len() > 1 {
        for i in (1..ordered.len()).rev() {
            let j = (next_u64(&mut rng) as usize) % (i + 1);
            ordered.swap(i, j);
        }
    }
    ordered
        .into_iter()
        .enumerate()
        .map(|(i, lbl)| (anon_id(i), lbl))
        .collect()
}

/// Return the canonical candidate labels for `mode` and budget `k` (excluding `base*`).
pub fn expected_candidate_labels(mode: RecursionMode, k: usize) -> Vec<String> {
    match mode {
        RecursionMode::Parallel => (1..=k).map(|i| format!("agg{i}")).collect(),
        RecursionMode::Sequential => (1..=k).map(|t| format!("c{t}")).collect(),
    }
}

/// Extract the text between `<tag>` and `</tag>`.
pub fn extract_xml_tag(text: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = text.find(&open)? + open.len();
    let end = text[start..].find(&close)? + start;
    Some(text[start..end].trim().to_string())
}

/// Extract the chosen candidate ID from a fenced ```` ```choice ... ``` ```` block.
pub fn parse_choice(text: &str) -> Option<String> {
    let marker = "```choice";
    let start = text.find(marker)? + marker.len();
    let rest = &text[start..];
    let end = rest.find("```")?;
    let id = rest[..end].trim();
    if !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        Some(id.to_string())
    } else {
        None
    }
}

/// Parse an `<experience>` + optional `<edits>` reflection block into an [`ExperienceRecord`].
pub fn parse_experience(text: &str) -> Option<ExperienceRecord> {
    let edits = extract_xml_tag(text, "edits").unwrap_or_default();
    let block = extract_xml_tag(text, "experience")?;
    let mut rec = ExperienceRecord {
        edits,
        ..Default::default()
    };
    for line in block.lines() {
        let trimmed = line.trim();
        if let Some(v) = trimmed.strip_prefix("cue:") {
            rec.cue = v.trim().to_string();
        } else if let Some(v) = trimmed.strip_prefix("lesson:") {
            rec.lesson = v.trim().to_string();
        } else if let Some(v) = trimmed.strip_prefix("evidence:") {
            rec.evidence = v.trim().to_string();
        } else if let Some(v) = trimmed.strip_prefix("confidence:") {
            rec.confidence = v.trim().to_string();
        }
    }
    if rec.is_complete() {
        Some(rec)
    } else {
        None
    }
}
