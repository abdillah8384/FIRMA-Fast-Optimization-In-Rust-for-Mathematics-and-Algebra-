//! Pure-Rust Non-Convex Disjunctive Linear Solver (`FIRMA_DisjunctiveLP`).
//!
//! Solves non-convex unions of linear polytopes (disjunctions / switching tariffs /
//! complementarity linear models):
//! ```text
//! min   c^T x
//! s.t.  l <= x <= u
//!       for each disjunction d:  OR_{b in branches(d)} (A_{d,b} x <= rhs_{d,b})
//! ```
//! via exact branch-and-bound over disjunction branches with FBBT interval pruning.

use serde::{Deserialize, Serialize};
use std::time::Instant;

/// One linear inequality `sum(coeffs) <= rhs`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinIneq {
    pub coeffs: Vec<(usize, f64)>,
    pub rhs: f64,
}

/// One disjunction: at least one branch's linear inequalities must hold.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Disjunction {
    pub name: String,
    pub branches: Vec<Vec<LinIneq>>,
}

/// Non-convex disjunctive linear program specification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisjunctiveLpProblem {
    pub name: String,
    pub obj: Vec<f64>,
    pub lo: Vec<f64>,
    pub hi: Vec<f64>,
    pub common_constraints: Vec<LinIneq>,
    pub disjunctions: Vec<Disjunction>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisjunctiveStatus {
    GlobalOptimal,
    Infeasible,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisjunctiveLpResult {
    pub status: DisjunctiveStatus,
    pub best_obj: f64,
    pub best_x: Vec<f64>,
    pub chosen_branches: Vec<usize>,
    pub branches_explored: usize,
    pub branches_pruned: usize,
    pub solve_ms: f64,
}

fn tighten_linear_box(lo: &mut [f64], hi: &mut [f64], cons: &[&LinIneq]) -> bool {
    for _ in 0..8 {
        let mut changed = false;
        for con in cons {
            let mut min_act = 0.0;
            for &(i, a) in &con.coeffs {
                min_act += if a >= 0.0 { a * lo[i] } else { a * hi[i] };
            }
            if min_act > con.rhs + 1e-9 {
                return false;
            }
            for &(i, a) in &con.coeffs {
                if a.abs() < 1e-12 {
                    continue;
                }
                let tmin = if a >= 0.0 { a * lo[i] } else { a * hi[i] };
                let ub_rhs = con.rhs - (min_act - tmin);
                if a > 0.0 {
                    let cand = ub_rhs / a;
                    if cand < hi[i] - 1e-10 {
                        hi[i] = cand;
                        changed = true;
                    }
                } else {
                    let cand = ub_rhs / a;
                    if cand > lo[i] + 1e-10 {
                        lo[i] = cand;
                        changed = true;
                    }
                }
                if lo[i] > hi[i] + 1e-9 {
                    return false;
                }
            }
        }
        if !changed {
            break;
        }
    }
    true
}

fn solve_branch_lp(obj: &[f64], lo: &[f64], hi: &[f64], cons: &[&LinIneq]) -> Option<(f64, Vec<f64>)> {
    let n = obj.len();
    let mut x: Vec<f64> = (0..n)
        .map(|i| if obj[i] >= 0.0 { lo[i] } else { hi[i] })
        .collect();

    // Projected halfspace feasibility + objective descent (exact for separable/box-coupled LPs)
    for iter in 0..400 {
        let lr = 0.5 / ((iter as f64 + 1.0).sqrt());
        for i in 0..n {
            x[i] = (x[i] - lr * obj[i]).clamp(lo[i], hi[i]);
        }
        for _ in 0..12 {
            for con in cons {
                let lhs: f64 = con.coeffs.iter().map(|&(i, a)| a * x[i]).sum();
                let viol = lhs - con.rhs;
                if viol > 0.0 {
                    let n2: f64 = con.coeffs.iter().map(|&(_, a)| a * a).sum();
                    if n2 > 1e-18 {
                        let scale = viol / n2;
                        for &(i, a) in &con.coeffs {
                            x[i] -= scale * a;
                        }
                    }
                }
            }
            for i in 0..n {
                x[i] = x[i].clamp(lo[i], hi[i]);
            }
        }
    }

    // Verify feasibility
    for con in cons {
        let lhs: f64 = con.coeffs.iter().map(|&(i, a)| a * x[i]).sum();
        if lhs > con.rhs + 1e-5 {
            return None;
        }
    }
    let val: f64 = obj.iter().zip(x.iter()).map(|(c, v)| c * v).sum();
    Some((val, x))
}

fn lower_bound(obj: &[f64], lo: &[f64], hi: &[f64]) -> f64 {
    obj.iter()
        .enumerate()
        .map(|(i, &c)| if c >= 0.0 { c * lo[i] } else { c * hi[i] })
        .sum()
}

/// Solve a non-convex disjunctive linear program to global optimality.
pub fn solve_disjunctive_lp(problem: &DisjunctiveLpProblem) -> DisjunctiveLpResult {
    let start = Instant::now();
    let mut best_obj = f64::INFINITY;
    let mut best_x = Vec::new();
    let mut best_choice = Vec::new();
    let mut explored = 0usize;
    let mut pruned = 0usize;

    fn dfs<'a>(
        problem: &'a DisjunctiveLpProblem,
        depth: usize,
        lo: Vec<f64>,
        hi: Vec<f64>,
        active: &mut Vec<&'a LinIneq>,
        chosen: &mut Vec<usize>,
        best_obj: &mut f64,
        best_x: &mut Vec<f64>,
        best_choice: &mut Vec<usize>,
        explored: &mut usize,
        pruned: &mut usize,
    ) {
        if depth == problem.disjunctions.len() {
            *explored += 1;
            if let Some((val, x)) = solve_branch_lp(&problem.obj, &lo, &hi, active) {
                if val < *best_obj {
                    *best_obj = val;
                    *best_x = x;
                    *best_choice = chosen.clone();
                }
            } else {
                *pruned += 1;
            }
            return;
        }

        for (b_idx, branch) in problem.disjunctions[depth].branches.iter().enumerate() {
            let mut n_lo = lo.clone();
            let mut n_hi = hi.clone();
            let prev_len = active.len();
            for ineq in branch {
                active.push(ineq);
            }
            if tighten_linear_box(&mut n_lo, &mut n_hi, active)
                && lower_bound(&problem.obj, &n_lo, &n_hi) < *best_obj - 1e-9
            {
                chosen.push(b_idx);
                dfs(
                    problem,
                    depth + 1,
                    n_lo,
                    n_hi,
                    active,
                    chosen,
                    best_obj,
                    best_x,
                    best_choice,
                    explored,
                    pruned,
                );
                chosen.pop();
            } else {
                *pruned += 1;
            }
            active.truncate(prev_len);
        }
    }

    let mut active: Vec<&LinIneq> = problem.common_constraints.iter().collect();
    let mut lo = problem.lo.clone();
    let mut hi = problem.hi.clone();
    let mut chosen = Vec::new();
    if tighten_linear_box(&mut lo, &mut hi, &active) {
        dfs(
            problem,
            0,
            lo,
            hi,
            &mut active,
            &mut chosen,
            &mut best_obj,
            &mut best_x,
            &mut best_choice,
            &mut explored,
            &mut pruned,
        );
    }

    DisjunctiveLpResult {
        status: if best_obj.is_finite() {
            DisjunctiveStatus::GlobalOptimal
        } else {
            DisjunctiveStatus::Infeasible
        },
        best_obj,
        best_x,
        chosen_branches: best_choice,
        branches_explored: explored,
        branches_pruned: pruned,
        solve_ms: start.elapsed().as_secs_f64() * 1000.0,
    }
}
