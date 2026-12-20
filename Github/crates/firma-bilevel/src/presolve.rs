//! Raw-Index-Preserving Bilevel Presolve (currency = complementarity pairs eliminated, Δk).
//!
//! Strictly obeys Beers' raw-index contract:
//! Reductions only pin pair status (`PrimalZero` / `DualZero`) and record bounds;
//! they NEVER shrink or renumber rows/columns, so every downstream index stays valid.

use serde::{Deserialize, Serialize};

use crate::kkt::{KktSystem, PairStatus};
use crate::model::LinearBilevelProblem;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PresolveAction {
    pub pair_id: usize,
    pub row_name: String,
    pub rule: String,
    pub new_status: PairStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PresolveReport {
    pub initial_pairs: usize,
    pub eliminated_pairs_delta_k: usize,
    pub remaining_pairs: usize,
    pub actions: Vec<PresolveAction>,
}

/// Applies safe, raw-index-preserving bilevel presolve rules directly on the KKT pairs.
pub fn run_bilevel_presolve(
    problem: &LinearBilevelProblem,
    kkt: &mut KktSystem,
    tol: f64,
) -> PresolveReport {
    let initial_pairs = kkt.active_pair_count();
    let mut actions = Vec::new();
    let safe_tol = if tol.is_finite() && tol >= 0.0 {
        tol
    } else {
        1e-9
    };

    for pair in &mut kkt.pairs {
        if pair.status != PairStatus::Active {
            continue;
        }
        let Some(row) = problem.follower_rows.get(pair.follower_row_idx) else {
            continue;
        };

        // Rule 1: Zero follower row (0'x + 0'y <= b). Dual multiplier has no effect on stationarity.
        let all_leader_zero = row.leader_coeffs.iter().all(|c| c.abs() <= safe_tol);
        let all_follower_zero = row.follower_coeffs.iter().all(|c| c.abs() <= safe_tol);
        if all_leader_zero && all_follower_zero {
            pair.status = PairStatus::DualZero;
            pair.dual_lambda_upper = Some(0.0);
            actions.push(PresolveAction {
                pair_id: pair.pair_id,
                row_name: pair.row_name.clone(),
                rule: "zero_follower_row_fix_lambda_zero".into(),
                new_status: PairStatus::DualZero,
            });
            continue;
        }

        // Rule 2: Compute safe primal slack upper bound from finite variable boxes.
        // In canonical `<=` form, slack s = b - (Cx + Dy).
        let mut min_activity = 0.0;
        let mut max_activity = 0.0;
        let mut bounded = true;

        for (coeff, v) in row.leader_coeffs.iter().zip(problem.leader_vars.iter()) {
            if *coeff == 0.0 {
                continue;
            }
            if !v.lower.is_finite() || !v.upper.is_finite() {
                bounded = false;
                break;
            }
            if *coeff > 0.0 {
                min_activity += coeff * v.lower;
                max_activity += coeff * v.upper;
            } else {
                min_activity += coeff * v.upper;
                max_activity += coeff * v.lower;
            }
        }
        if bounded {
            for (coeff, v) in row.follower_coeffs.iter().zip(problem.follower_vars.iter()) {
                if *coeff == 0.0 {
                    continue;
                }
                if !v.lower.is_finite() || !v.upper.is_finite() {
                    bounded = false;
                    break;
                }
                if *coeff > 0.0 {
                    min_activity += coeff * v.lower;
                    max_activity += coeff * v.upper;
                } else {
                    min_activity += coeff * v.upper;
                    max_activity += coeff * v.lower;
                }
            }
        }

        if bounded && min_activity.is_finite() && max_activity.is_finite() {
            let max_slack = (row.rhs - min_activity).max(0.0);
            let min_slack = row.rhs - max_activity;
            pair.primal_slack_upper = Some(max_slack);

            // Strictly redundant follower row: even at max activity, `s > tol` always -> `λ = 0`.
            if min_slack > safe_tol {
                pair.status = PairStatus::DualZero;
                pair.dual_lambda_upper = Some(0.0);
                actions.push(PresolveAction {
                    pair_id: pair.pair_id,
                    row_name: pair.row_name.clone(),
                    rule: "redundant_row_strictly_positive_slack_fix_lambda_zero".into(),
                    new_status: PairStatus::DualZero,
                });
            }
        }
    }

    let remaining_pairs = kkt.active_pair_count();
    PresolveReport {
        initial_pairs,
        eliminated_pairs_delta_k: initial_pairs.saturating_sub(remaining_pairs),
        remaining_pairs,
        actions,
    }
}
