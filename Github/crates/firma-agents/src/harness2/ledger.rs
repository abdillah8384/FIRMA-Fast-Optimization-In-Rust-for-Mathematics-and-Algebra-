//! Budget accounting for Harness² recursion: `R = 4k` rollouts and `P = 3k` stages.
//!
//! Pure-Rust port of `google-research/harness2` `harness2/core/ledger.py`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use thiserror::Error;

/// Expected rollout count: `k` shared base + `2k` candidate probes + `k` compositions.
pub fn expected_rollouts(k: usize) -> usize {
    4 * k
}

/// Expected improvement-stage count: `k` INV + `k` DOM + `k` compositions.
pub fn expected_sessions(k: usize) -> usize {
    3 * k
}

#[derive(Debug, Error)]
#[error("{0}")]
pub struct BudgetError(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LedgerKind {
    Rollout,
    Session,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub kind: LedgerKind,
    pub label: String,
    pub usd: f64,
    pub cached: bool,
    pub attempts: usize,
}

/// Records every rollout and improvement stage spent on a single `(mode, task_id)`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ledger {
    pub mode: String,
    pub task_id: String,
    pub k: usize,
    pub entries: Vec<LedgerEntry>,
}

impl Ledger {
    pub fn new(mode: impl Into<String>, task_id: impl Into<String>, k: usize) -> Self {
        Self {
            mode: mode.into(),
            task_id: task_id.into(),
            k,
            entries: Vec::new(),
        }
    }

    pub fn rollout(&mut self, label: impl Into<String>, usd: f64, cached: bool) {
        self.entries.push(LedgerEntry {
            kind: LedgerKind::Rollout,
            label: label.into(),
            usd,
            cached,
            attempts: 1,
        });
    }

    pub fn session(&mut self, label: impl Into<String>, usd: f64, cached: bool, attempts: usize) {
        self.entries.push(LedgerEntry {
            kind: LedgerKind::Session,
            label: label.into(),
            usd,
            cached,
            attempts,
        });
    }

    pub fn r_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.kind == LedgerKind::Rollout)
            .count()
    }

    pub fn p_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.kind == LedgerKind::Session)
            .count()
    }

    pub fn total_usd(&self) -> f64 {
        let s: f64 = self.entries.iter().map(|e| e.usd).sum();
        (s * 1_000_000.0).round() / 1_000_000.0
    }

    pub fn labels(&self, kind: LedgerKind) -> Vec<&str> {
        self.entries
            .iter()
            .filter(|e| e.kind == kind)
            .map(|e| e.label.as_str())
            .collect()
    }

    /// Enforce exact `R = 4k`, `P = 3k`, and zero duplicate labels.
    pub fn assert_identity(&self) -> Result<(), BudgetError> {
        let want_r = expected_rollouts(self.k);
        let want_p = expected_sessions(self.k);
        let rl = self.labels(LedgerKind::Rollout);
        let sl = self.labels(LedgerKind::Session);
        let mut dupes = BTreeSet::new();

        for group in [&rl, &sl] {
            let mut seen = BTreeSet::new();
            for lbl in group {
                if !seen.insert(*lbl) {
                    dupes.insert(*lbl);
                }
            }
        }

        if dupes.is_empty() && self.r_count() == want_r && self.p_count() == want_p {
            return Ok(());
        }

        let mut msg = format!(
            "{}-{} {}: R={} (want {want_r}), P={} (want {want_p})",
            self.mode,
            self.k,
            self.task_id,
            self.r_count(),
            self.p_count()
        );
        if !dupes.is_empty() {
            msg.push_str(&format!(" | DUPLICATE labels: {:?}", dupes));
        }
        Err(BudgetError(msg))
    }
}
