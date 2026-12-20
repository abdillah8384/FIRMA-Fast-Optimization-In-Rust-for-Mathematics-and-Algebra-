//! Parallel and sequential task-level recursion (`Propose–Probe–Compose`).
//!
//! Pure-Rust port of `google-research/harness2` `harness2/core/recursion.py` and the
//! minimal adapter/proposer seams from `harness2/core/spec.py`.
//!
//! Each mode schedules exact budget:
//! - `R = 4k` rollouts (`k` shared base + `2k` candidate probes + `k` compositions)
//! - `P = 3k` improvement stages (`k` INV + `k` DOM + `k` compositions)

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::harness2::ledger::{expected_rollouts, expected_sessions, Ledger};
use crate::harness2::selection::extract_xml_tag;
use crate::harness2::tree::{
    self, default_reserved_scripts, DiversityReport, HarnessTree, SurfaceSpec,
};

pub const STAGE_ATTEMPTS: usize = 2;

/// Task-level recursion mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecursionMode {
    /// Parallel recursion: `k` INV + `k` DOM probes, then `k` aggregations (`agg1..aggk`).
    Parallel,
    /// Sequential recursion: `k` successive Propose–Probe–Compose rounds (`c1..ck`).
    Sequential,
}

impl RecursionMode {
    pub fn token(self) -> &'static str {
        match self {
            RecursionMode::Parallel => "agg",
            RecursionMode::Sequential => "seq",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "parallel" | "agg" => Some(RecursionMode::Parallel),
            "sequential" | "seq" => Some(RecursionMode::Sequential),
            _ => None,
        }
    }
}

/// Static execution plan describing budgets and stage labels for `(mode, k)`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionPlan {
    pub mode: RecursionMode,
    pub mode_token: String,
    pub k: usize,
    pub expected_rollouts: usize,
    pub expected_sessions: usize,
    pub base_rollouts: Vec<String>,
    pub stage_labels: Vec<String>,
    pub candidate_rollouts: Vec<String>,
    pub final_rollouts: Vec<String>,
}

/// Compute the deterministic Propose–Probe–Compose budget and label schedule.
pub fn plan_for(mode: RecursionMode, k: usize) -> ExecutionPlan {
    let base_rollouts = (1..=k).map(|i| format!("base{i}")).collect();
    let (stage_labels, candidate_rollouts, final_rollouts) = match mode {
        RecursionMode::Parallel => {
            let mut stages = Vec::with_capacity(3 * k);
            let mut cands = Vec::with_capacity(2 * k);
            let mut finals = Vec::with_capacity(k);
            for i in 1..=k {
                stages.push(format!("inv{i}"));
                cands.push(format!("inv{i}"));
            }
            for i in 1..=k {
                stages.push(format!("dom{i}"));
                cands.push(format!("dom{i}"));
            }
            for i in 1..=k {
                let lbl = format!("agg{i}");
                stages.push(lbl.clone());
                finals.push(lbl);
            }
            (stages, cands, finals)
        }
        RecursionMode::Sequential => {
            let mut stages = Vec::with_capacity(3 * k);
            let mut cands = Vec::with_capacity(2 * k);
            let mut finals = Vec::with_capacity(k);
            for t in 1..=k {
                stages.push(format!("s{t}.inv"));
                stages.push(format!("s{t}.dom"));
                stages.push(format!("c{t}"));
                cands.push(format!("s{t}.inv"));
                cands.push(format!("s{t}.dom"));
                finals.push(format!("c{t}"));
            }
            (stages, cands, finals)
        }
    };
    ExecutionPlan {
        mode,
        mode_token: mode.token().to_string(),
        k,
        expected_rollouts: expected_rollouts(k),
        expected_sessions: expected_sessions(k),
        base_rollouts,
        stage_labels,
        candidate_rollouts,
        final_rollouts,
    }
}

/// Summary of one finished rollout (never carries a grader score).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunView {
    pub label: String,
    pub run_id: String,
    pub run_dir: PathBuf,
    pub ok: bool,
    pub delivered: bool,
    pub cost_usd: f64,
    pub wall_s: f64,
    pub error: String,
}

/// Outcome of one improvement stage (including retry metadata).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Stage {
    pub label: String,
    pub dim: String,
    pub tree: HarnessTree,
    pub kept_base: bool,
    pub fell_back: bool,
    pub error: String,
    pub usd: f64,
    pub attempts: usize,
    pub cached: bool,
    pub notes: String,
}

/// Full outcome of running a task in `Parallel` or `Sequential` mode.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModeResult {
    pub mode: String,
    pub task_id: String,
    pub k: usize,
    pub stages: Vec<Stage>,
    pub trees: BTreeMap<String, HarnessTree>,
    pub rollouts: BTreeMap<String, RunView>,
    pub finals: Vec<String>,
    pub ledger: Ledger,
    pub similarity: DiversityReport,
    pub errors: Vec<String>,
}

impl ModeResult {
    pub fn is_ok(&self) -> bool {
        !self.finals.is_empty() && self.errors.is_empty()
    }

    pub fn fell_back(&self) -> Vec<&str> {
        self.stages
            .iter()
            .filter(|s| s.fell_back)
            .map(|s| s.label.as_str())
            .collect()
    }
}

/// Reply returned by a [`Proposer`] for one improvement, selection, or reflection call.
#[derive(Debug, Clone)]
pub struct ProposerReply {
    pub label: String,
    pub text: String,
    pub ok: bool,
    pub attempts: usize,
    pub cost_usd: f64,
    pub cached: bool,
    pub proposed_tree: Option<HarnessTree>,
}

/// Minimal seam for a model-backed or deterministic harness improver.
pub trait Proposer {
    fn propose(
        &mut self,
        label: &str,
        dim: &str,
        task_prompt: &str,
        current_harness: &HarnessTree,
        evidence: &BTreeMap<String, RunView>,
        retry_error: Option<&str>,
    ) -> Result<ProposerReply, String>;
}

/// Minimal seam for a domain/benchmark adapter inside FIRMA v0.4.0.
pub trait HarnessAdapter {
    fn surface(&self) -> &SurfaceSpec;
    fn task_prompt(&self, task_id: &str) -> String;
    fn base_harness(&self) -> HarnessTree;
    fn allow_subagents(&self) -> bool {
        false
    }
    fn reserved_scripts(&self) -> BTreeSet<String> {
        default_reserved_scripts()
    }
    fn validate_adapter_tree(&self, _tree: &HarnessTree) -> Result<(), String> {
        Ok(())
    }
    fn execute(
        &mut self,
        task_id: &str,
        harness: &HarnessTree,
        label: &str,
        run_id: &str,
    ) -> RunView;
}

/// Guard against leaking grader verdicts/scores into harnesses or the experience library.
pub fn assert_tree_has_no_grader_verdicts(tree: &HarnessTree) -> Result<(), String> {
    const FORBIDDEN: &[&str] = &[
        "grader_verdict",
        "rubric_score",
        "pass_rate_from_judge",
        "ground_truth_answer",
        "judge_score:",
    ];
    for (rel, content) in tree {
        let low = content.to_ascii_lowercase();
        for marker in FORBIDDEN {
            if low.contains(marker) {
                return Err(format!(
                    "grader verdict marker `{marker}` leaked into harness file `{rel}`"
                ));
            }
        }
    }
    Ok(())
}

fn accept_tree<A: HarnessAdapter>(
    adapter: &A,
    new_tree: &mut HarnessTree,
    fallback: &HarnessTree,
) -> (bool, Option<String>) {
    let surface = adapter.surface();
    let _ = tree::autotrigger(surface, new_tree, None);
    let diff = tree::diff_summary(surface, fallback, new_tree);
    let kept_base = diff.is_empty();
    let res = tree::validate_tree(
        surface,
        new_tree,
        adapter.allow_subagents(),
        None,
        &adapter.reserved_scripts(),
    )
    .and_then(|_| adapter.validate_adapter_tree(new_tree))
    .and_then(|_| assert_tree_has_no_grader_verdicts(new_tree));
    (kept_base, res.err())
}

fn run_stage<A: HarnessAdapter, P: Proposer>(
    label: &str,
    dim: &str,
    task_id: &str,
    fallback: &HarnessTree,
    adapter: &mut A,
    proposer: &mut P,
    evidence: &BTreeMap<String, RunView>,
) -> Stage {
    let task_prompt = adapter.task_prompt(task_id);
    let mut err: Option<String> = None;
    let mut usd = 0.0;
    let mut attempts = 0;
    let mut all_cached = true;

    for _attempt in 1..=STAGE_ATTEMPTS {
        let reply = match proposer.propose(
            label,
            dim,
            &task_prompt,
            fallback,
            evidence,
            err.as_deref(),
        ) {
            Ok(r) => r,
            Err(e) => {
                err = Some(e);
                attempts += 1;
                all_cached = false;
                break;
            }
        };
        usd += reply.cost_usd;
        attempts += if reply.cached { 0 } else { reply.attempts.max(1) };
        all_cached = all_cached && reply.cached;

        let Some(mut candidate) = reply.proposed_tree else {
            err = Some("proposer returned no harness tree".to_string());
            continue;
        };
        if candidate.is_empty() {
            err = Some("harness tree came back empty; edit files instead of deleting all".to_string());
            continue;
        }
        let (kept_base, validation_err) = accept_tree(adapter, &mut candidate, fallback);
        if let Some(e) = validation_err {
            err = Some(e);
            continue;
        }
        let notes = extract_xml_tag(&reply.text, "notes").unwrap_or_else(|| reply.text.trim().to_string());
        return Stage {
            label: label.to_string(),
            dim: dim.to_string(),
            tree: candidate,
            kept_base,
            fell_back: false,
            error: String::new(),
            usd,
            attempts,
            cached: all_cached,
            notes,
        };
    }

    Stage {
        label: label.to_string(),
        dim: dim.to_string(),
        tree: fallback.clone(),
        kept_base: false,
        fell_back: true,
        error: err.unwrap_or_default(),
        usd,
        attempts,
        cached: all_cached,
        notes: String::new(),
    }
}

/// Run parallel task-level recursion (`inv1..k`, `dom1..k`, `agg1..k`) with `R=4k`, `P=3k`.
pub fn run_parallel<A: HarnessAdapter, P: Proposer>(
    task_id: &str,
    k: usize,
    adapter: &mut A,
    proposer: &mut P,
) -> ModeResult {
    let base_tree = adapter.base_harness();
    let mut ledger = Ledger::new(RecursionMode::Parallel.token(), task_id, k);
    let mut stages = Vec::new();
    let mut trees = BTreeMap::new();
    let mut rollouts = BTreeMap::new();
    let mut errors = Vec::new();

    // 1. k shared base rollouts
    let mut base_evidence = BTreeMap::new();
    for i in 1..=k {
        let lbl = format!("base{i}");
        let rv = adapter.execute(task_id, &base_tree, &lbl, &format!("{task_id}.{lbl}"));
        ledger.rollout(&lbl, rv.cost_usd, false);
        base_evidence.insert(lbl.clone(), rv.clone());
        rollouts.insert(lbl, rv);
    }

    // 2. k INV + k DOM proposals and probes
    let mut pool_evidence = base_evidence.clone();
    for dim in ["inv", "dom"] {
        for i in 1..=k {
            let lbl = format!("{dim}{i}");
            let st = run_stage(&lbl, dim, task_id, &base_tree, adapter, proposer, &base_evidence);
            ledger.session(&lbl, st.usd, st.cached, st.attempts);
            let cand_tree = st.tree.clone();
            trees.insert(lbl.clone(), cand_tree.clone());
            stages.push(st);

            let rv = adapter.execute(task_id, &cand_tree, &lbl, &format!("{task_id}.{lbl}"));
            ledger.rollout(&lbl, rv.cost_usd, false);
            pool_evidence.insert(lbl.clone(), rv.clone());
            rollouts.insert(lbl, rv);
        }
    }

    // 3. k compositions (`agg1..aggk`)
    let mut finals = Vec::with_capacity(k);
    for i in 1..=k {
        let lbl = format!("agg{i}");
        let st = run_stage(&lbl, "agg", task_id, &base_tree, adapter, proposer, &pool_evidence);
        ledger.session(&lbl, st.usd, st.cached, st.attempts);
        let final_tree = st.tree.clone();
        trees.insert(lbl.clone(), final_tree.clone());
        stages.push(st);

        let rv = adapter.execute(task_id, &final_tree, &lbl, &format!("{task_id}.{lbl}"));
        ledger.rollout(&lbl, rv.cost_usd, false);
        rollouts.insert(lbl.clone(), rv);
        finals.push(lbl);
    }

    if let Err(e) = ledger.assert_identity() {
        errors.push(e.to_string());
    }
    let final_trees: BTreeMap<String, HarnessTree> = finals
        .iter()
        .filter_map(|lbl| trees.get(lbl).map(|t| (lbl.clone(), t.clone())))
        .collect();
    let similarity = tree::diversity(&final_trees);

    ModeResult {
        mode: RecursionMode::Parallel.token().to_string(),
        task_id: task_id.to_string(),
        k,
        stages,
        trees,
        rollouts,
        finals,
        ledger,
        similarity,
        errors,
    }
}

/// Run sequential task-level recursion (`s1..sk` -> `c1..ck`) with `R=4k`, `P=3k`.
pub fn run_sequential<A: HarnessAdapter, P: Proposer>(
    task_id: &str,
    k: usize,
    adapter: &mut A,
    proposer: &mut P,
) -> ModeResult {
    let base_tree = adapter.base_harness();
    let mut current_tree = base_tree.clone();
    let mut ledger = Ledger::new(RecursionMode::Sequential.token(), task_id, k);
    let mut stages = Vec::new();
    let mut trees = BTreeMap::new();
    let mut rollouts = BTreeMap::new();
    let mut errors = Vec::new();

    // 1. k shared base rollouts
    let mut evidence = BTreeMap::new();
    for i in 1..=k {
        let lbl = format!("base{i}");
        let rv = adapter.execute(task_id, &base_tree, &lbl, &format!("{task_id}.{lbl}"));
        ledger.rollout(&lbl, rv.cost_usd, false);
        evidence.insert(lbl.clone(), rv.clone());
        rollouts.insert(lbl, rv);
    }

    // 2. k successive Propose–Probe–Compose steps
    let mut finals = Vec::with_capacity(k);
    for t in 1..=k {
        for dim in ["inv", "dom"] {
            let lbl = format!("s{t}.{dim}");
            let st = run_stage(&lbl, dim, task_id, &current_tree, adapter, proposer, &evidence);
            ledger.session(&lbl, st.usd, st.cached, st.attempts);
            let cand_tree = st.tree.clone();
            trees.insert(lbl.clone(), cand_tree.clone());
            stages.push(st);

            let rv = adapter.execute(task_id, &cand_tree, &lbl, &format!("{task_id}.{lbl}"));
            ledger.rollout(&lbl, rv.cost_usd, false);
            evidence.insert(lbl.clone(), rv.clone());
            rollouts.insert(lbl, rv);
        }

        let lbl = format!("c{t}");
        let st = run_stage(&lbl, "compose", task_id, &current_tree, adapter, proposer, &evidence);
        ledger.session(&lbl, st.usd, st.cached, st.attempts);
        let composed = st.tree.clone();
        trees.insert(lbl.clone(), composed.clone());
        stages.push(st);

        let rv = adapter.execute(task_id, &composed, &lbl, &format!("{task_id}.{lbl}"));
        ledger.rollout(&lbl, rv.cost_usd, false);
        evidence.insert(lbl.clone(), rv.clone());
        rollouts.insert(lbl.clone(), rv);

        current_tree = composed;
        finals.push(lbl);
    }

    if let Err(e) = ledger.assert_identity() {
        errors.push(e.to_string());
    }
    let final_trees: BTreeMap<String, HarnessTree> = finals
        .iter()
        .filter_map(|lbl| trees.get(lbl).map(|t| (lbl.clone(), t.clone())))
        .collect();
    let similarity = tree::diversity(&final_trees);

    ModeResult {
        mode: RecursionMode::Sequential.token().to_string(),
        task_id: task_id.to_string(),
        k,
        stages,
        trees,
        rollouts,
        finals,
        ledger,
        similarity,
        errors,
    }
}

/// Convenience helper for persisting a `ModeResult` JSON summary to disk.
pub fn save_mode_result(result: &ModeResult, path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(result)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(path, json)
}
