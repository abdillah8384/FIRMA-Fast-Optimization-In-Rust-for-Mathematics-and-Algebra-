//! Embedded Harness² — Recursive Agent Harnessing Engine (Pure Rust).
//!
//! Ported from `google-research/harness2` and embedded natively into `firma-agents`
//! with zero additional external crate dependencies.
//!
//! Two coupled loops keep model weights fixed:
//! - **Task-level recursion** (`recursion`): contrastive Propose–Probe–Compose in
//!   `Parallel` (`agg1..aggk`) or `Sequential` (`c1..ck`) mode with exact budget
//!   `R = 4k` rollouts and `P = 3k` improvement stages (`ledger`).
//! - **Harnessing-level recursion** (`library`): persistent per-domain experience
//!   library storing adopted full `c1..c8` component trees (`tree`) and structured
//!   lessons (`EXPERIENCE.md` + `INDEX.md`) guarded against grader verdict leaks.

pub mod ledger;
pub mod library;
pub mod recursion;
pub mod selection;
pub mod tree;

pub use ledger::{expected_rollouts, expected_sessions, BudgetError, Ledger, LedgerEntry, LedgerKind};
pub use library::{domain_dir, root_for, slug, ExperienceRecord, Library};
pub use recursion::{
    assert_tree_has_no_grader_verdicts, plan_for, run_parallel, run_sequential, save_mode_result,
    ExecutionPlan, HarnessAdapter, ModeResult, Proposer, ProposerReply, RecursionMode, RunView,
    Stage, STAGE_ATTEMPTS,
};
pub use selection::{
    anon_id, assign_ids, expected_candidate_labels, extract_xml_tag, parse_choice,
    parse_experience, Selection,
};
pub use tree::{
    always_on_text, autotrigger, check_hooks, default_reserved_scripts, diff_summary, diversity,
    is_allowed, normalize_rel, read_tree, skill_names, subagent_names, validate_tree,
    with_dir_lock, write_tree, DiversityReport, HarnessTree, SurfaceSpec, TreeCensus,
    TreeDiffSummary, RESERVED_SCRIPTS,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    struct DemoAdapter {
        surface: SurfaceSpec,
        amounts: BTreeMap<String, Vec<f64>>,
    }

    impl DemoAdapter {
        fn new() -> Self {
            let mut amounts = BTreeMap::new();
            amounts.insert("ledger-1".to_string(), vec![100.25, -20.10, 5.00]);
            amounts.insert("ledger-2".to_string(), vec![35.50, -10.25, -5.00]);
            Self {
                surface: SurfaceSpec::firma_default(),
                amounts,
            }
        }
    }

    impl HarnessAdapter for DemoAdapter {
        fn surface(&self) -> &SurfaceSpec {
            &self.surface
        }

        fn task_prompt(&self, _task_id: &str) -> String {
            "Sum every signed amount in ledger.csv. Return Total: with two decimal places.".into()
        }

        fn base_harness(&self) -> HarnessTree {
            let mut t = HarnessTree::new();
            t.insert(
                "systemprompt.md".into(),
                "Reconcile the ledger using python scripts/summarize.py.\n".into(),
            );
            t.insert("AGENTS.md".into(), "Follow signed accounting rules.\n".into());
            t.insert(
                "scripts/summarize.py".into(),
                "total = sum(a for a in amounts if a > 0)\n".into(),
            );
            t
        }

        fn execute(
            &mut self,
            task_id: &str,
            harness: &HarnessTree,
            label: &str,
            run_id: &str,
        ) -> RunView {
            let script = harness
                .get("scripts/summarize.py")
                .map(String::as_str)
                .unwrap_or("");
            let signed = !script.contains("if a > 0");
            let total: f64 = self.amounts[task_id]
                .iter()
                .filter(|&&a| signed || a > 0.0)
                .sum();
            RunView {
                label: label.into(),
                run_id: run_id.into(),
                run_dir: PathBuf::from(format!("runs/demo/{run_id}")),
                ok: true,
                delivered: true,
                cost_usd: 0.0,
                wall_s: 0.01,
                error: format!("Total: {total:.2}"),
            }
        }
    }

    struct DemoProposer;

    impl Proposer for DemoProposer {
        fn propose(
            &mut self,
            label: &str,
            _dim: &str,
            _task_prompt: &str,
            current_harness: &HarnessTree,
            _evidence: &BTreeMap<String, RunView>,
            _retry_error: Option<&str>,
        ) -> Result<ProposerReply, String> {
            let mut updated = current_harness.clone();
            if let Some(script) = updated.get_mut("scripts/summarize.py") {
                *script = script.replace(" if a > 0", "");
            }
            Ok(ProposerReply {
                label: label.into(),
                text: "<notes>Keep signed amounts: base omitted credits.</notes>".into(),
                ok: true,
                attempts: 1,
                cost_usd: 0.0,
                cached: false,
                proposed_tree: Some(updated),
            })
        }
    }

    #[test]
    fn parallel_and_sequential_meet_exact_budget_identity() {
        let mut adapter = DemoAdapter::new();
        let mut proposer = DemoProposer;

        let par = run_parallel("ledger-1", 2, &mut adapter, &mut proposer);
        assert!(par.is_ok(), "parallel errors: {:?}", par.errors);
        assert_eq!(par.ledger.r_count(), 8);
        assert_eq!(par.ledger.p_count(), 6);
        assert_eq!(par.finals, vec!["agg1", "agg2"]);
        assert_eq!(par.rollouts["base1"].error, "Total: 105.25");
        assert_eq!(par.rollouts["agg1"].error, "Total: 85.15");

        let seq = run_sequential("ledger-2", 2, &mut adapter, &mut proposer);
        assert!(seq.is_ok(), "sequential errors: {:?}", seq.errors);
        assert_eq!(seq.ledger.r_count(), 8);
        assert_eq!(seq.ledger.p_count(), 6);
        assert_eq!(seq.finals, vec!["c1", "c2"]);
        assert_eq!(seq.rollouts["base1"].error, "Total: 35.50");
        assert_eq!(seq.rollouts["c2"].error, "Total: 20.25");
    }

    #[test]
    fn tree_autotrigger_validation_and_verdict_guard() {
        let surface = SurfaceSpec::firma_default();
        let mut t = HarnessTree::new();
        t.insert("systemprompt.md".into(), "Optimize power flow.\n".into());
        t.insert(
            "skills/iis_repair/SKILL.md".into(),
            "---\nname: iis_repair\ndescription: Repair @soft constraints only\n---\nBody\n".into(),
        );
        // Untriggered skill fails initially
        assert!(validate_tree(&surface, &t, false, None, &default_reserved_scripts()).is_err());

        // Autotrigger repairs it
        let fixed = autotrigger(&surface, &mut t, None);
        assert_eq!(fixed, vec!["iis_repair"]);
        let census = validate_tree(&surface, &t, false, None, &default_reserved_scripts())
            .expect("autotriggered tree should validate");
        assert_eq!(census.skills, 1);

        // Grader verdict leak is blocked
        t.insert("AGENTS.md".into(), "rubric_score: 0.99\n".into());
        assert!(assert_tree_has_no_grader_verdicts(&t).is_err());
    }

    #[test]
    fn experience_library_persists_and_rebuilds_index() {
        let tmp = std::env::temp_dir().join(format!(
            "firma_harness2_lib_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        let surface = SurfaceSpec::firma_default();
        let lib = Library::new(&tmp, "energy / mpc", surface);

        let mut h = HarnessTree::new();
        h.insert("systemprompt.md".into(), "Signed ledger accounting.\n".into());
        let exp = ExperienceRecord {
            cue: "When ledger has credits and debits".into(),
            lesson: "Keep both signs in scripts/summarize.py".into(),
            evidence: "Removing positive-only filter matched signed total".into(),
            confidence: "high".into(),
            edits: "scripts/summarize.py: removed if a > 0".into(),
        };
        let added = lib
            .add("ledger-1", &h, "Matched signed total", "agg1", "run1", &exp)
            .expect("add should succeed");
        assert!(added.is_some());
        assert!(lib.context_dir().is_some());
        let index_text = std::fs::read_to_string(lib.index()).expect("INDEX.md should exist");
        assert!(index_text.contains("ledger-1"));
        assert!(index_text.contains("When ledger has credits and debits"));
        assert_eq!(lib.entries(), vec!["ledger-1"]);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn deterministic_selection_ids_and_parsing() {
        let labels = vec!["agg1".into(), "agg2".into(), "agg3".into()];
        let map1 = assign_ids(&labels, "task-1", 3, "agg");
        let map2 = assign_ids(&labels, "task-1", 3, "agg");
        assert_eq!(map1, map2);
        assert_eq!(map1.len(), 3);
        assert_eq!(anon_id(0), "A");
        assert_eq!(anon_id(26), "AA");

        let reply = "<why>Best residual.</why>\n```choice\nB\n```\n<experience>\ncue: Ill-conditioned QP\nlesson: Scale matrix\nevidence: Residual dropped 1e-3 -> 1e-9\n</experience>";
        assert_eq!(parse_choice(reply).as_deref(), Some("B"));
        assert_eq!(extract_xml_tag(reply, "why").as_deref(), Some("Best residual."));
        let exp = parse_experience(reply).expect("experience should parse");
        assert_eq!(exp.cue, "Ill-conditioned QP");
    }

    #[test]
    fn normalize_rel_rejects_escapes_and_handles_windows_slashes() {
        assert_eq!(
            normalize_rel(r".\skills\mpc_tune\SKILL.md").unwrap(),
            "skills/mpc_tune/SKILL.md"
        );
        assert!(normalize_rel("../outside.md").is_err());
        assert!(normalize_rel("/etc/passwd").is_err());
    }
}
