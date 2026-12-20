//! FIRMA v0.4.0 — Big-M-Free Complementarity Branch-and-Bound Bilevel Framework.
//!
//! Adapted from Beers (https://github.com/thkleinert/Beers, MIT License) by
//! Thomas Kleinert, Henri Lefebvre, and Martin Schmidt.

pub mod branch;
pub mod kkt;
pub mod model;
pub mod presolve;

pub use branch::{
    apply_branch_fix, select_branch_pair, BilevelOptions, BranchDecision, BranchRule,
    NodeRelaxationValues,
};
pub use kkt::{ComplementarityPair, KktSystem, PairStatus, StationarityRow};
pub use model::{
    parse_mibs_aux, AuxAnnotations, BilevelMode, BilevelModelError, LinearBilevelProblem,
    LinearRow, ObjSense, RowSense, VariableSpec,
};
pub use presolve::{run_bilevel_presolve, PresolveAction, PresolveReport};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct BilevelReport {
    pub problem_name: String,
    pub mode: BilevelMode,
    pub uses_big_m: bool,
    pub kkt: KktSystem,
    pub presolve: Option<PresolveReport>,
    pub next_branch: Option<BranchDecision>,
}

/// Runs the complete Beers-style bilevel analysis pipeline:
/// 1. Mode gate check (`MipLp` requires `options.bilevel_allow_mip_lp`)
/// 2. Canonical regime-rule check & Big-M-free KKT construction
/// 3. Optional raw-index-preserving bilevel presolve (reports `Δk` pairs eliminated)
/// 4. Optional complementarity branching recommendation from relaxation values
pub fn analyze_bilevel_problem(
    problem: &LinearBilevelProblem,
    options: &BilevelOptions,
    relaxation: Option<&NodeRelaxationValues>,
) -> Result<BilevelReport, BilevelModelError> {
    if problem.mode == BilevelMode::MipLp && !options.bilevel_allow_mip_lp {
        return Err(BilevelModelError::MipLpDisallowed);
    }

    let mut kkt = KktSystem::build(problem)?;
    let presolve = if options.bilevel_presolve {
        Some(run_bilevel_presolve(problem, &mut kkt, options.bilevel_compl_tol))
    } else {
        None
    };

    let next_branch = relaxation.and_then(|vals| select_branch_pair(&kkt, vals, options));

    Ok(BilevelReport {
        problem_name: problem.name.clone(),
        mode: problem.mode,
        uses_big_m: kkt.uses_big_m,
        kkt,
        presolve,
        next_branch,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_market_problem() -> LinearBilevelProblem {
        let leader_vars = vec![VariableSpec {
            name: "bid_price".into(),
            lower: 18.0,
            upper: 85.0,
            is_integer: false,
        }];
        let follower_vars = vec![VariableSpec {
            name: "dispatch".into(),
            lower: 0.0,
            upper: 100.0,
            is_integer: false,
        }];
        let mut p = LinearBilevelProblem::new(
            "StrategicBidding",
            BilevelMode::LpLp,
            leader_vars,
            follower_vars,
            vec![0.5],
            vec![-67.0],
            ObjSense::Minimize,
            vec![1.0],
        )
        .unwrap();
        // Follower capacity: dispatch <= 100 (active)
        p.add_follower_row("Cap", vec![0.0], vec![1.0], RowSense::Le, 100.0)
            .unwrap();
        // Follower minimum: dispatch >= 40 -> negated to -dispatch <= -40
        p.add_follower_row("Req", vec![0.0], vec![1.0], RowSense::Ge, 40.0)
            .unwrap();
        // Strictly redundant row: dispatch <= 500 (max activity 100 < 500 -> λ = 0)
        p.add_follower_row("RedundantCap", vec![0.0], vec![1.0], RowSense::Le, 500.0)
            .unwrap();
        p
    }

    #[test]
    fn canonicalizes_ge_rows_and_minimize_follower_objective() {
        let p = sample_market_problem();
        assert_eq!(p.follower_obj_max, vec![-1.0]);
        assert_eq!(p.follower_rows[1].name, "Req");
        assert_eq!(p.follower_rows[1].follower_coeffs, vec![-1.0]);
        assert_eq!(p.follower_rows[1].rhs, -40.0);
    }

    #[test]
    fn presolve_eliminates_redundant_pair_preserving_raw_indices() {
        let p = sample_market_problem();
        let opts = BilevelOptions::default();
        let report = analyze_bilevel_problem(&p, &opts, None).unwrap();
        assert!(!report.uses_big_m);
        let pre = report.presolve.unwrap();
        assert_eq!(pre.initial_pairs, 3);
        assert_eq!(pre.eliminated_pairs_delta_k, 1);
        assert_eq!(pre.remaining_pairs, 2);
        // Raw indices preserved: row 2 is still at index 2.
        assert_eq!(report.kkt.pairs[2].follower_row_idx, 2);
        assert_eq!(report.kkt.pairs[2].status, PairStatus::DualZero);
    }

    #[test]
    fn branches_on_most_violated_complementarity_pair() {
        let p = sample_market_problem();
        let opts = BilevelOptions::default();
        let vals = NodeRelaxationValues {
            primal_slacks: vec![2.5, 10.0, 400.0],
            dual_lambdas: vec![1.5, 0.8, 0.0],
        };
        let report = analyze_bilevel_problem(&p, &opts, Some(&vals)).unwrap();
        let dec = report.next_branch.unwrap();
        assert_eq!(dec.row_name, "Req"); // 10.0 * 0.8 = 8.0 > 2.5 * 1.5 = 3.75
        assert_eq!(dec.left_child_fix, PairStatus::PrimalZero);
        assert_eq!(dec.right_child_fix, PairStatus::DualZero);
        let left = apply_branch_fix(&report.kkt, dec.pair_id, dec.left_child_fix);
        assert_eq!(left.active_pair_count(), 1);
    }

    #[test]
    fn mip_lp_mode_requires_explicit_opt_in() {
        let mut p = sample_market_problem();
        p.mode = BilevelMode::MipLp;
        let err = analyze_bilevel_problem(&p, &BilevelOptions::default(), None);
        assert!(matches!(err, Err(BilevelModelError::MipLpDisallowed)));
    }

    #[test]
    fn aux_parser_accepts_valid_and_refuses_malformed() {
        let valid = "N 2\nM 1\nLC 1\nLC 2\nLR 0\nLO 3.5\nLO -1.0\nOS 1\n";
        let aux = parse_mibs_aux(valid).unwrap();
        assert_eq!(aux.follower_col_indices, vec![1, 2]);
        assert_eq!(aux.follower_row_indices, vec![0]);
        assert_eq!(aux.sense, ObjSense::Minimize);

        let bad = "N 2\nM 1\nLC 1\nLR 0\nLO 3.5\nOS 9\n";
        assert!(matches!(
            parse_mibs_aux(bad),
            Err(BilevelModelError::MalformedAux { .. })
        ));
    }
}
