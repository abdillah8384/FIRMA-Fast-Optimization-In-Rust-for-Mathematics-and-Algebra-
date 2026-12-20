//! Big-M-Free KKT Reformulation with Registered Complementarity Pairs.
//!
//! Instead of introducing one binary variable and one Big-M constant per follower row,
//! every optimality condition `λ_i · (b_i - C_i x - D_i y) = 0` is registered as an
//! explicit `ComplementarityPair` enforced directly by complementarity branch-and-bound.

use serde::{Deserialize, Serialize};

use crate::model::{BilevelModelError, LinearBilevelProblem};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PairStatus {
    /// Pair is open and must be enforced by branching.
    Active,
    /// Primal slack fixed to 0 (constraint is tight/active).
    PrimalZero,
    /// Dual multiplier `λ_i` fixed to 0 (constraint is inactive/non-binding).
    DualZero,
}

/// Registered complementarity condition `s_i * λ_i = 0` (no binary, no Big-M).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ComplementarityPair {
    pub pair_id: usize,
    pub follower_row_idx: usize,
    pub row_name: String,
    pub status: PairStatus,
    pub primal_slack_upper: Option<f64>,
    pub dual_lambda_upper: Option<f64>,
}

/// Stationarity row in canonical maximize convention for follower variable `y_j`:
/// `sum_i D_{i,j} * λ_i >= f_max[j]` (with `λ_i >= 0`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct StationarityRow {
    pub follower_var_idx: usize,
    pub var_name: String,
    /// Pairs of `(follower_row_idx, D_{i,j})`.
    pub dual_terms: Vec<(usize, f64)>,
    pub rhs_f_max: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct KktSystem {
    pub problem_name: String,
    pub n_leader_vars: usize,
    pub n_follower_vars: usize,
    pub n_primal_rows: usize,
    pub stationarity_rows: Vec<StationarityRow>,
    pub pairs: Vec<ComplementarityPair>,
    pub uses_big_m: bool,
}

impl KktSystem {
    pub fn build(problem: &LinearBilevelProblem) -> Result<Self, BilevelModelError> {
        problem.validate_regime_rule()?;

        let mut stationarity_rows = Vec::with_capacity(problem.follower_vars.len());
        for (j, y_var) in problem.follower_vars.iter().enumerate() {
            let mut dual_terms = Vec::new();
            for (i, row) in problem.follower_rows.iter().enumerate() {
                if let Some(&coeff) = row.follower_coeffs.get(j) {
                    if coeff != 0.0 {
                        dual_terms.push((i, coeff));
                    }
                }
            }
            let rhs_f_max = problem.follower_obj_max.get(j).copied().unwrap_or(0.0);
            stationarity_rows.push(StationarityRow {
                follower_var_idx: j,
                var_name: y_var.name.clone(),
                dual_terms,
                rhs_f_max,
            });
        }

        let pairs = problem
            .follower_rows
            .iter()
            .enumerate()
            .map(|(i, row)| ComplementarityPair {
                pair_id: i,
                follower_row_idx: i,
                row_name: row.name.clone(),
                status: PairStatus::Active,
                primal_slack_upper: None,
                dual_lambda_upper: None,
            })
            .collect();

        Ok(Self {
            problem_name: problem.name.clone(),
            n_leader_vars: problem.leader_vars.len(),
            n_follower_vars: problem.follower_vars.len(),
            n_primal_rows: problem.follower_rows.len(),
            stationarity_rows,
            pairs,
            uses_big_m: false,
        })
    }

    pub fn active_pair_count(&self) -> usize {
        self.pairs
            .iter()
            .filter(|p| p.status == PairStatus::Active)
            .count()
    }
}
