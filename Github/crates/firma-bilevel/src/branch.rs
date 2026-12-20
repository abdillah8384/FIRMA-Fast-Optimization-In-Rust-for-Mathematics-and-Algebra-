//! Complementarity Branch-and-Bound Engine (Big-M-Free).
//!
//! For each open `ComplementarityPair` `(s_i, λ_i)` where `s_i * λ_i > tol`:
//! - Left child fixes `s_i = 0` (`PairStatus::PrimalZero`)
//! - Right child fixes `λ_i = 0` (`PairStatus::DualZero`)

use serde::{Deserialize, Serialize};

use crate::kkt::{KktSystem, PairStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BranchRule {
    MostViolated,
    MaxDual,
    FirstUnfixed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct BilevelOptions {
    pub bilevel_presolve: bool,
    pub bilevel_branch_rule: BranchRule,
    pub bilevel_compl_tol: f64,
    pub bilevel_max_nodes: usize,
    /// Mirrors Beers' explicit gate for leader-integrality-preserving MIP-LP mode.
    pub bilevel_allow_mip_lp: bool,
}

impl Default for BilevelOptions {
    fn default() -> Self {
        Self {
            bilevel_presolve: true,
            bilevel_branch_rule: BranchRule::MostViolated,
            bilevel_compl_tol: 1e-6,
            bilevel_max_nodes: 100_000,
            bilevel_allow_mip_lp: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct NodeRelaxationValues {
    pub primal_slacks: Vec<f64>,
    pub dual_lambdas: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct BranchDecision {
    pub pair_id: usize,
    pub row_name: String,
    pub violation: f64,
    pub rule_used: BranchRule,
    pub left_child_fix: PairStatus,
    pub right_child_fix: PairStatus,
}

/// Selects the next complementarity pair to branch on, or `None` if all open pairs
/// satisfy complementarity within `options.bilevel_compl_tol`.
pub fn select_branch_pair(
    kkt: &KktSystem,
    values: &NodeRelaxationValues,
    options: &BilevelOptions,
) -> Option<BranchDecision> {
    let tol = if options.bilevel_compl_tol.is_finite() && options.bilevel_compl_tol >= 0.0 {
        options.bilevel_compl_tol
    } else {
        1e-6
    };

    let mut best: Option<(usize, String, f64, f64)> = None;

    for pair in &kkt.pairs {
        if pair.status != PairStatus::Active {
            continue;
        }
        let s = values
            .primal_slacks
            .get(pair.follower_row_idx)
            .copied()
            .unwrap_or(0.0);
        let lam = values
            .dual_lambdas
            .get(pair.follower_row_idx)
            .copied()
            .unwrap_or(0.0);
        if !s.is_finite() || !lam.is_finite() {
            continue;
        }
        let viol = s.abs() * lam.abs();
        if viol <= tol {
            continue;
        }

        let replace = match best {
            None => true,
            Some((_, _, best_viol, best_lam)) => match options.bilevel_branch_rule {
                BranchRule::MostViolated => viol > best_viol,
                BranchRule::MaxDual => lam.abs() > best_lam,
                BranchRule::FirstUnfixed => false,
            },
        };

        if replace {
            best = Some((pair.pair_id, pair.row_name.clone(), viol, lam.abs()));
            if options.bilevel_branch_rule == BranchRule::FirstUnfixed {
                break;
            }
        }
    }

    best.map(|(pair_id, row_name, violation, _)| BranchDecision {
        pair_id,
        row_name,
        violation,
        rule_used: options.bilevel_branch_rule,
        left_child_fix: PairStatus::PrimalZero,
        right_child_fix: PairStatus::DualZero,
    })
}

/// Applies a branching fix to a cloned KKT system (producing a left or right child node).
pub fn apply_branch_fix(kkt: &KktSystem, pair_id: usize, fix: PairStatus) -> KktSystem {
    let mut child = kkt.clone();
    if let Some(pair) = child.pairs.iter_mut().find(|p| p.pair_id == pair_id) {
        pair.status = fix;
        match fix {
            PairStatus::PrimalZero => pair.primal_slack_upper = Some(0.0),
            PairStatus::DualZero => pair.dual_lambda_upper = Some(0.0),
            PairStatus::Active => {}
        }
    }
    child
}
