//! Pure-Rust Extended Cutting Plane (ECP / ALPHAECP-style) and
//! Extended Supporting Hyperplane (ESH / SHOT-style) solvers for convex MINLP/NLP.
//!
//! - **ECP**: evaluates the most-violated nonlinear constraint `g_j(x_k) > 0` at the
//!   current iterate and appends a tangent cut `g_j(x_k) + grad g_j(x_k)^T (x - x_k) <= 0`.
//! - **ESH**: performs bisection between a strictly feasible interior point `x_int` and
//!   `x_k` to locate the boundary root `x_b` where `max_j g_j(x_b) == 0`, then appends
//!   the stronger supporting hyperplane cut at `x_b`.

use serde::{Deserialize, Serialize};
use std::time::Instant;

/// Generic nonlinear problem oracle (`g_j(x) <= 0`) over box `[lo, hi]`.
pub trait NonlinearOracle {
    fn num_vars(&self) -> usize;
    fn num_constraints(&self) -> usize;
    fn bounds(&self) -> (&[f64], &[f64]);
    fn objective(&self, x: &[f64]) -> f64;
    fn objective_grad(&self, x: &[f64], out: &mut [f64]);
    fn constraint(&self, j: usize, x: &[f64]) -> f64;
    fn constraint_grad(&self, j: usize, x: &[f64], out: &mut [f64]);
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuttingPlaneConfig {
    pub max_iters: usize,
    pub tol: f64,
    pub step_size: f64,
    pub bisection_steps: usize,
}

impl Default for CuttingPlaneConfig {
    fn default() -> Self {
        Self {
            max_iters: 120,
            tol: 1e-5,
            step_size: 0.25,
            bisection_steps: 24,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CuttingPlaneStatus {
    Optimal,
    MaxIterations,
    NoInteriorPoint,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuttingPlaneResult {
    pub method: String,
    pub status: CuttingPlaneStatus,
    pub obj: f64,
    pub x: Vec<f64>,
    pub max_viol: f64,
    pub cuts_added: usize,
    pub iterations: usize,
    pub solve_ms: f64,
}

struct Halfspace {
    grad: Vec<f64>,
    rhs: f64, // grad^T x <= rhs
}

fn project_halfspaces(x: &mut [f64], lo: &[f64], hi: &[f64], cuts: &[Halfspace], sweeps: usize) {
    for _ in 0..sweeps {
        for cut in cuts {
            let lhs: f64 = cut.grad.iter().zip(x.iter()).map(|(g, v)| g * v).sum();
            let viol = lhs - cut.rhs;
            if viol > 0.0 {
                let norm_sq: f64 = cut.grad.iter().map(|g| g * g).sum();
                if norm_sq > 1e-18 {
                    let scale = viol / norm_sq;
                    for (v, g) in x.iter_mut().zip(cut.grad.iter()) {
                        *v -= scale * g;
                    }
                }
            }
        }
        for i in 0..x.len() {
            x[i] = x[i].clamp(lo[i], hi[i]);
        }
    }
}

fn most_violated<O: NonlinearOracle>(oracle: &O, x: &[f64]) -> (usize, f64) {
    let mut best_j = 0;
    let mut best_v = f64::NEG_INFINITY;
    for j in 0..oracle.num_constraints() {
        let v = oracle.constraint(j, x);
        if v > best_v {
            best_v = v;
            best_j = j;
        }
    }
    (best_j, best_v)
}

fn bisect_boundary<O: NonlinearOracle>(
    oracle: &O,
    x_int: &[f64],
    x_out: &[f64],
    steps: usize,
) -> Vec<f64> {
    let mut a = 0.0_f64;
    let mut b = 1.0_f64;
    let mut mid = vec![0.0; x_int.len()];
    for _ in 0..steps {
        let t = 0.5 * (a + b);
        for i in 0..mid.len() {
            mid[i] = x_int[i] + t * (x_out[i] - x_int[i]);
        }
        let (_, v) = most_violated(oracle, &mid);
        if v <= 0.0 {
            a = t;
        } else {
            b = t;
        }
    }
    for i in 0..mid.len() {
        mid[i] = x_int[i] + a * (x_out[i] - x_int[i]);
    }
    mid
}

/// Solve via **Extended Cutting Plane (ECP / ALPHAECP-style)**.
pub fn solve_ecp<O: NonlinearOracle>(
    oracle: &O,
    x0: &[f64],
    cfg: &CuttingPlaneConfig,
) -> CuttingPlaneResult {
    let start = Instant::now();
    let n = oracle.num_vars();
    let (lo, hi) = oracle.bounds();
    let mut x = x0.to_vec();
    for i in 0..n {
        x[i] = x[i].clamp(lo[i], hi[i]);
    }
    let mut obj_grad = vec![0.0; n];
    let mut con_grad = vec![0.0; n];
    let mut cuts: Vec<Halfspace> = Vec::new();
    let mut iters = 0;

    let mut max_viol = most_violated(oracle, &x).1.max(0.0);
    for k in 0..cfg.max_iters {
        iters = k + 1;
        oracle.objective_grad(&x, &mut obj_grad);
        let lr = cfg.step_size / ((k as f64 + 1.0).sqrt());
        for i in 0..n {
            x[i] = (x[i] - lr * obj_grad[i]).clamp(lo[i], hi[i]);
        }
        project_halfspaces(&mut x, lo, hi, &cuts, 25);

        let (j, v) = most_violated(oracle, &x);
        max_viol = v.max(0.0);
        if max_viol > cfg.tol {
            oracle.constraint_grad(j, &x, &mut con_grad);
            let rhs: f64 = con_grad.iter().zip(x.iter()).map(|(g, xi)| g * xi).sum::<f64>() - v;
            cuts.push(Halfspace {
                grad: con_grad.clone(),
                rhs,
            });
            project_halfspaces(&mut x, lo, hi, &cuts, 25);
            max_viol = most_violated(oracle, &x).1.max(0.0);
        } else if k > 10 && obj_grad.iter().map(|g| g * g).sum::<f64>().sqrt() < cfg.tol * 10.0 {
            break;
        }
    }

    let status = if max_viol <= cfg.tol {
        CuttingPlaneStatus::Optimal
    } else {
        CuttingPlaneStatus::MaxIterations
    };

    CuttingPlaneResult {
        method: "FIRMA_ECP".into(),
        status,
        obj: oracle.objective(&x),
        x,
        max_viol,
        cuts_added: cuts.len(),
        iterations: iters,
        solve_ms: start.elapsed().as_secs_f64() * 1000.0,
    }
}

/// Solve via **Extended Supporting Hyperplane (ESH / SHOT-style)** given an interior feasible point `x_int`.
pub fn solve_esh<O: NonlinearOracle>(
    oracle: &O,
    x_int: &[f64],
    cfg: &CuttingPlaneConfig,
) -> CuttingPlaneResult {
    let start = Instant::now();
    if most_violated(oracle, x_int).1 > 0.0 {
        return CuttingPlaneResult {
            method: "FIRMA_ESH".into(),
            status: CuttingPlaneStatus::NoInteriorPoint,
            obj: f64::INFINITY,
            x: x_int.to_vec(),
            max_viol: most_violated(oracle, x_int).1,
            cuts_added: 0,
            iterations: 0,
            solve_ms: start.elapsed().as_secs_f64() * 1000.0,
        };
    }

    let n = oracle.num_vars();
    let (lo, hi) = oracle.bounds();
    let mut x = x_int.to_vec();
    let mut obj_grad = vec![0.0; n];
    let mut con_grad = vec![0.0; n];
    let mut cuts: Vec<Halfspace> = Vec::new();
    let mut iters = 0;
    let mut max_viol = 0.0_f64;

    for k in 0..cfg.max_iters {
        iters = k + 1;
        oracle.objective_grad(&x, &mut obj_grad);
        let lr = cfg.step_size / ((k as f64 + 1.0).sqrt());
        for i in 0..n {
            x[i] = (x[i] - lr * obj_grad[i]).clamp(lo[i], hi[i]);
        }
        project_halfspaces(&mut x, lo, hi, &cuts, 25);

        let (_, v) = most_violated(oracle, &x);
        max_viol = v.max(0.0);
        if max_viol > cfg.tol {
            let x_b = bisect_boundary(oracle, x_int, &x, cfg.bisection_steps);
            let (j_b, v_b) = most_violated(oracle, &x_b);
            oracle.constraint_grad(j_b, &x_b, &mut con_grad);
            let rhs: f64 = con_grad
                .iter()
                .zip(x_b.iter())
                .map(|(g, xi)| g * xi)
                .sum::<f64>()
                - v_b;
            cuts.push(Halfspace {
                grad: con_grad.clone(),
                rhs,
            });
            project_halfspaces(&mut x, lo, hi, &cuts, 25);
            max_viol = most_violated(oracle, &x).1.max(0.0);
        }
    }

    let status = if max_viol <= cfg.tol {
        CuttingPlaneStatus::Optimal
    } else {
        CuttingPlaneStatus::MaxIterations
    };

    CuttingPlaneResult {
        method: "FIRMA_ESH".into(),
        status,
        obj: oracle.objective(&x),
        x,
        max_viol,
        cuts_added: cuts.len(),
        iterations: iters,
        solve_ms: start.elapsed().as_secs_f64() * 1000.0,
    }
}
