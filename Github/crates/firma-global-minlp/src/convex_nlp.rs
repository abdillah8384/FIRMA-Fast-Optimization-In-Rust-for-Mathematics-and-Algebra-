//! Pure-Rust Convex Nonlinear Interior-Point / Penalty-Barrier Solver (`FIRMA_ConvexNLP`).
//!
//! Solves smooth convex nonlinear programs:
//! ```text
//! min   f(x)
//! s.t.  g_j(x) <= 0   (j = 0..m-1)
//!       l <= x <= u
//! ```
//! using a smooth quadratic-penalty continuation paired with projected
//! Armijo backtracking gradient descent over the [`NonlinearOracle`] trait.

use serde::{Deserialize, Serialize};
use std::time::Instant;

use crate::esh_ecp::NonlinearOracle;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvexNlpConfig {
    pub outer_iters: usize,
    pub inner_iters: usize,
    pub initial_rho: f64,
    pub rho_growth: f64,
    pub tol: f64,
    pub initial_step: f64,
}

impl Default for ConvexNlpConfig {
    fn default() -> Self {
        Self {
            outer_iters: 12,
            inner_iters: 180,
            initial_rho: 4.0,
            rho_growth: 2.5,
            tol: 1e-5,
            initial_step: 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConvexNlpStatus {
    Optimal,
    MaxIterations,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvexNlpResult {
    pub status: ConvexNlpStatus,
    pub obj: f64,
    pub x: Vec<f64>,
    pub max_viol: f64,
    pub grad_norm: f64,
    pub outer_iters: usize,
    pub solve_ms: f64,
}

fn merit<O: NonlinearOracle>(oracle: &O, x: &[f64], lambda: &[f64], rho: f64) -> (f64, f64) {
    let mut val = oracle.objective(x);
    let mut max_viol = 0.0_f64;
    for j in 0..oracle.num_constraints() {
        let g = oracle.constraint(j, x);
        max_viol = max_viol.max(g.max(0.0));
        let shifted = (lambda[j] + rho * g).max(0.0);
        val += (shifted * shifted - lambda[j] * lambda[j]) / (2.0 * rho);
    }
    (val, max_viol)
}

fn merit_grad<O: NonlinearOracle>(
    oracle: &O,
    x: &[f64],
    lambda: &[f64],
    rho: f64,
    out: &mut [f64],
    tmp: &mut [f64],
) {
    oracle.objective_grad(x, out);
    for j in 0..oracle.num_constraints() {
        let g = oracle.constraint(j, x);
        let eff = (lambda[j] + rho * g).max(0.0);
        if eff > 0.0 {
            oracle.constraint_grad(j, x, tmp);
            for (o, t) in out.iter_mut().zip(tmp.iter()) {
                *o += eff * (*t);
            }
        }
    }
}

/// Solve a smooth convex nonlinear program via Augmented Lagrangian Armijo gradient descent.
pub fn solve_convex_nlp<O: NonlinearOracle>(
    oracle: &O,
    x0: &[f64],
    cfg: &ConvexNlpConfig,
) -> ConvexNlpResult {
    let start = Instant::now();
    let n = oracle.num_vars();
    let m = oracle.num_constraints();
    let (lo, hi) = oracle.bounds();
    let mut x = x0.to_vec();
    for i in 0..n {
        x[i] = x[i].clamp(lo[i], hi[i]);
    }
    let mut lambda = vec![0.0; m];
    let mut grad = vec![0.0; n];
    let mut tmp = vec![0.0; n];
    let mut trial = vec![0.0; n];
    let mut rho = cfg.initial_rho;
    let mut max_viol = 0.0;
    let mut grad_norm = f64::INFINITY;
    let mut outer_done = 0;

    for outer in 0..cfg.outer_iters {
        outer_done = outer + 1;
        for _inner in 0..cfg.inner_iters {
            let (f_cur, mv) = merit(oracle, &x, &lambda, rho);
            max_viol = mv;
            merit_grad(oracle, &x, &lambda, rho, &mut grad, &mut tmp);

            // Projected gradient norm
            let mut pg2 = 0.0;
            for i in 0..n {
                let d = (x[i] - grad[i]).clamp(lo[i], hi[i]) - x[i];
                pg2 += d * d;
            }
            grad_norm = pg2.sqrt();
            if grad_norm <= cfg.tol * 0.5 && max_viol <= cfg.tol {
                break;
            }

            // Armijo backtracking line search
            let mut step = cfg.initial_step;
            let mut accepted = false;
            for _ls in 0..24 {
                let mut dir_dot = 0.0;
                for i in 0..n {
                    trial[i] = (x[i] - step * grad[i]).clamp(lo[i], hi[i]);
                    dir_dot += grad[i] * (trial[i] - x[i]);
                }
                let (f_new, _) = merit(oracle, &trial, &lambda, rho);
                if f_new <= f_cur + 1e-4 * dir_dot {
                    x.copy_from_slice(&trial);
                    accepted = true;
                    break;
                }
                step *= 0.5;
            }
            if !accepted {
                break;
            }
        }
        let (_, mv) = merit(oracle, &x, &lambda, rho);
        max_viol = mv;
        if max_viol <= cfg.tol && grad_norm <= cfg.tol * 10.0 {
            break;
        }
        // Dual multiplier update (Rockafellar-Wets Augmented Lagrangian)
        for j in 0..m {
            let g = oracle.constraint(j, &x);
            lambda[j] = (lambda[j] + rho * g).max(0.0);
        }
        rho *= cfg.rho_growth;
    }

    let status = if max_viol <= cfg.tol {
        ConvexNlpStatus::Optimal
    } else {
        ConvexNlpStatus::MaxIterations
    };

    ConvexNlpResult {
        status,
        obj: oracle.objective(&x),
        x,
        max_viol,
        grad_norm,
        outer_iters: outer_done,
        solve_ms: start.elapsed().as_secs_f64() * 1000.0,
    }
}
