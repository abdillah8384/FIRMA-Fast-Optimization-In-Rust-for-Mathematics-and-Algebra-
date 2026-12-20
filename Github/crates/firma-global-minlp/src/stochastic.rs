//! Pure-Rust Two-Stage Convex Stochastic Programming Solver (`FIRMA_StochasticDE`).
//!
//! Solves both **Risk-Neutral (Expected Value)** and **Risk-Averse (CVaR_α)**
//! two-stage convex stochastic programs (similar to GAMS `DE` / `DECIS`):
//! ```text
//! min_{x in [l, u]}  c^T x + (1 - lambda) * E[Q(x, xi)] + lambda * CVaR_alpha(Q(x, xi))
//! ```
//! where each scenario `s` supplies a convex recourse oracle `Q_s(x)` and its subgradient.

use serde::{Deserialize, Serialize};
use std::time::Instant;

/// One uncertainty scenario with probability weight and convex recourse oracle.
pub trait RecourseScenario {
    fn probability(&self) -> f64;
    /// Evaluate recourse cost `Q_s(x)` and write its subgradient into `subgrad_out`.
    fn eval_with_subgrad(&self, x: &[f64], subgrad_out: &mut [f64]) -> f64;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StochasticConfig {
    /// Risk aversion blend in `[0, 1]`: `0` = pure expected value, `1` = pure CVaR.
    pub risk_weight: f64,
    /// Tail confidence level in `(0, 1)` (e.g. `0.95` for CVaR_95).
    pub cvar_alpha: f64,
    pub max_iters: usize,
    pub step_size: f64,
}

impl Default for StochasticConfig {
    fn default() -> Self {
        Self {
            risk_weight: 0.0,
            cvar_alpha: 0.95,
            max_iters: 300,
            step_size: 0.5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StochasticResult {
    pub total_obj: f64,
    pub first_stage_cost: f64,
    pub expected_recourse: f64,
    pub var_alpha: f64,
    pub cvar_alpha: f64,
    pub x: Vec<f64>,
    pub scenario_costs: Vec<f64>,
    pub iterations: usize,
    pub solve_ms: f64,
}

/// Compute weighted empirical `VaR_alpha` and `CVaR_alpha` from `(prob, cost)` pairs.
pub fn compute_var_cvar(probs_costs: &[(f64, f64)], alpha: f64) -> (f64, f64) {
    if probs_costs.is_empty() {
        return (0.0, 0.0);
    }
    let mut sorted = probs_costs.to_vec();
    sorted.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let total_p: f64 = sorted.iter().map(|(p, _)| *p).sum();
    let norm = if total_p > 0.0 { total_p } else { 1.0 };

    let mut cum = 0.0;
    let mut var = sorted.last().unwrap().1;
    for &(p, c) in &sorted {
        cum += p / norm;
        if cum >= alpha - 1e-12 {
            var = c;
            break;
        }
    }
    let tail_prob = (1.0 - alpha).max(1e-9);
    let excess: f64 = sorted
        .iter()
        .map(|&(p, c)| (p / norm) * (c - var).max(0.0))
        .sum();
    let cvar = var + excess / tail_prob;
    (var, cvar)
}

/// Solve a two-stage convex stochastic program (expected value + Rockafellar-Uryasev CVaR).
pub fn solve_stochastic_de<S: RecourseScenario>(
    first_stage_cost: &[f64],
    lo: &[f64],
    hi: &[f64],
    scenarios: &[S],
    cfg: &StochasticConfig,
) -> StochasticResult {
    let start = Instant::now();
    let n = first_stage_cost.len();
    let total_p: f64 = scenarios.iter().map(|s| s.probability()).sum();
    let p_norm = if total_p > 0.0 { total_p } else { 1.0 };
    let lambda = cfg.risk_weight.clamp(0.0, 1.0);
    let tail_scale = 1.0 / (1.0 - cfg.cvar_alpha).max(1e-6);

    let mut x: Vec<f64> = (0..n).map(|i| 0.5 * (lo[i] + hi[i])).collect();
    let mut eta = 0.0_f64; // Rockafellar-Uryasev VaR auxiliary variable
    let mut sub = vec![0.0; n];
    let mut grad_x = vec![0.0; n];
    let mut best_obj = f64::INFINITY;
    let mut best_x = x.clone();
    let mut best_sc_costs = vec![0.0; scenarios.len()];
    let mut best_exp = 0.0;
    let mut best_var = 0.0;
    let mut best_cvar = 0.0;

    for k in 0..cfg.max_iters {
        let mut sc_costs = Vec::with_capacity(scenarios.len());
        let mut pairs = Vec::with_capacity(scenarios.len());
        let mut exp_rec = 0.0;
        let mut cvar_excess = 0.0;
        let mut grad_eta = lambda;
        grad_x.copy_from_slice(first_stage_cost);

        for s in scenarios {
            let p = s.probability() / p_norm;
            let q = s.eval_with_subgrad(&x, &mut sub);
            sc_costs.push(q);
            pairs.push((p, q));
            exp_rec += p * q;

            let ev_w = (1.0 - lambda) * p;
            let cvar_w = if q > eta {
                cvar_excess += p * (q - eta);
                grad_eta -= lambda * p * tail_scale;
                lambda * p * tail_scale
            } else {
                0.0
            };
            let w = ev_w + cvar_w;
            for i in 0..n {
                grad_x[i] += w * sub[i];
            }
        }

        let fs_cost: f64 = first_stage_cost
            .iter()
            .zip(x.iter())
            .map(|(c, xi)| c * xi)
            .sum();
        let (var_a, cvar_a) = compute_var_cvar(&pairs, cfg.cvar_alpha);
        let obj = fs_cost + (1.0 - lambda) * exp_rec + lambda * cvar_a;
        if obj < best_obj {
            best_obj = obj;
            best_x = x.clone();
            best_sc_costs = sc_costs;
            best_exp = exp_rec;
            best_var = var_a;
            best_cvar = cvar_a;
        }

        let lr = cfg.step_size / ((k as f64 + 1.0).sqrt());
        for i in 0..n {
            x[i] = (x[i] - lr * grad_x[i]).clamp(lo[i], hi[i]);
        }
        if lambda > 0.0 {
            eta -= lr * grad_eta * (1.0 + cvar_excess.abs().min(1.0));
        }
    }

    let first_cost: f64 = first_stage_cost
        .iter()
        .zip(best_x.iter())
        .map(|(c, xi)| c * xi)
        .sum();

    StochasticResult {
        total_obj: best_obj,
        first_stage_cost: first_cost,
        expected_recourse: best_exp,
        var_alpha: best_var,
        cvar_alpha: best_cvar,
        x: best_x,
        scenario_costs: best_sc_costs,
        iterations: cfg.max_iters,
        solve_ms: start.elapsed().as_secs_f64() * 1000.0,
    }
}
