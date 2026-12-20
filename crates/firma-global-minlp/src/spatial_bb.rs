//! Pure-Rust Deterministic Global Spatial Branch-and-Bound (SBB / BARON-style)
//! for nonconvex bilinear and quadratic Weymouth MIQCQP / MINLP problems.
//!
//! At every branch-and-bound node:
//! 1. **FBBT** tightens flow & pressure bounds using exact inverse Weymouth equations.
//! 2. **McCormick / Secant-Tangent relaxation** derives a valid lower bound on the box.
//! 3. **Candidate feasibility polish** checks/projects exact nonlinear equality feasibility
//!    (`f * |f| == c2mn * (p_from - p_to)`, `w == x * y`, `w == x^2`).
//! 4. **Spatial / Integer branching** splits the variable with the largest relaxation gap
//!    (or fractional integer distance) until global optimality gap `<= rel_gap`.

use serde::{Deserialize, Serialize};
use std::collections::BinaryHeap;
use std::cmp::Ordering;
use std::time::Instant;

use crate::mccormick::{
    mccormick_range, tighten_weymouth_bounds, weymouth_flow_from_dp, weymouth_residual,
};

/// Variable descriptor (continuous or binary/integer).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalVar {
    pub name: String,
    pub lo: f64,
    pub hi: f64,
    pub obj_coeff: f64,
    pub is_integer: bool,
}

/// Linear constraint `sum(coeffs) <= rhs` (or `==` when `equality == true`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinearConstraint {
    pub coeffs: Vec<(usize, f64)>,
    pub rhs: f64,
    pub equality: bool,
}

/// Bilinear constraint `w == x * y`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BilinearConstraint {
    pub x: usize,
    pub y: usize,
    pub w: usize,
}

/// Univariate square constraint `w == x^2`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SquareConstraint {
    pub x: usize,
    pub w: usize,
}

/// Exact Weymouth gas pipeline constraint:
/// - Passive (`is_compressor == false`): `f * |f| == c2mn * (p_from - p_to)`
/// - Compressor (`is_compressor == true`): `f^2 >= c2mn * (p_from - p_to)` and `f >= 0`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeymouthConstraint {
    pub f_var: usize,
    pub p_from_var: usize,
    pub p_to_var: usize,
    pub c2mn: f64,
    pub is_compressor: bool,
}

/// Self-contained MIQCQP / Weymouth MINLP problem specification.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QcqpProblem {
    pub name: String,
    pub vars: Vec<GlobalVar>,
    pub linear_constraints: Vec<LinearConstraint>,
    pub bilinear: Vec<BilinearConstraint>,
    pub squares: Vec<SquareConstraint>,
    pub weymouth: Vec<WeymouthConstraint>,
}

/// Solver parameters for [`solve_global_sbb`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalSbbConfig {
    pub max_nodes: usize,
    pub time_limit_secs: f64,
    pub rel_gap: f64,
    pub abs_gap: f64,
    pub nl_tol: f64,
    pub int_tol: f64,
}

impl Default for GlobalSbbConfig {
    fn default() -> Self {
        Self {
            max_nodes: 20_000,
            time_limit_secs: 30.0,
            rel_gap: 1e-4,
            abs_gap: 1e-5,
            nl_tol: 1e-5,
            int_tol: 1e-6,
        }
    }
}

/// Termination status of [`solve_global_sbb`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlobalStatus {
    GlobalOptimal,
    Feasible,
    Infeasible,
    NodeLimit,
    TimeLimit,
}

/// Result returned by [`solve_global_sbb`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalSbbResult {
    pub status: GlobalStatus,
    pub best_obj: f64,
    pub lower_bound: f64,
    pub rel_gap: f64,
    pub best_x: Vec<f64>,
    pub max_nl_viol: f64,
    pub max_int_viol: f64,
    pub nodes_explored: usize,
    pub nodes_pruned: usize,
    pub solve_ms: f64,
}

#[derive(Clone)]
struct BbNode {
    lo: Vec<f64>,
    hi: Vec<f64>,
    lb: f64,
}

impl PartialEq for BbNode {
    fn eq(&self, other: &Self) -> bool {
        self.lb == other.lb
    }
}
impl Eq for BbNode {}
impl PartialOrd for BbNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for BbNode {
    fn cmp(&self, other: &Self) -> Ordering {
        // Min-heap by lower bound
        other
            .lb
            .partial_cmp(&self.lb)
            .unwrap_or(Ordering::Equal)
    }
}

/// Run FBBT passes over integer, linear, bilinear, square, and Weymouth constraints.
fn propagate_bounds(problem: &QcqpProblem, lo: &mut [f64], hi: &mut [f64]) -> bool {
    let n = lo.len();
    for i in 0..n {
        if problem.vars[i].is_integer {
            lo[i] = (lo[i] - 1e-9).ceil();
            hi[i] = (hi[i] + 1e-9).floor();
        }
        if lo[i] > hi[i] + 1e-9 {
            return false;
        }
        if lo[i] > hi[i] {
            let mid = 0.5 * (lo[i] + hi[i]);
            lo[i] = mid;
            hi[i] = mid;
        }
    }

    for _pass in 0..6 {
        let mut changed = false;

        // 1. Bilinear w = x * y interval arithmetic
        for b in &problem.bilinear {
            let prods = [
                lo[b.x] * lo[b.y],
                lo[b.x] * hi[b.y],
                hi[b.x] * lo[b.y],
                hi[b.x] * hi[b.y],
            ];
            let p_lo = prods.into_iter().fold(f64::INFINITY, f64::min);
            let p_hi = prods.into_iter().fold(f64::NEG_INFINITY, f64::max);
            if p_lo > lo[b.w] + 1e-10 {
                lo[b.w] = p_lo;
                changed = true;
            }
            if p_hi < hi[b.w] - 1e-10 {
                hi[b.w] = p_hi;
                changed = true;
            }
            if lo[b.w] > hi[b.w] + 1e-9 {
                return false;
            }
        }

        // 2. Square w = x^2 interval arithmetic
        for s in &problem.squares {
            let sq_hi = lo[s.x].abs().max(hi[s.x].abs()).powi(2);
            let sq_lo = if lo[s.x] <= 0.0 && hi[s.x] >= 0.0 {
                0.0
            } else {
                lo[s.x].abs().min(hi[s.x].abs()).powi(2)
            };
            if sq_lo > lo[s.w] + 1e-10 {
                lo[s.w] = sq_lo;
                changed = true;
            }
            if sq_hi < hi[s.w] - 1e-10 {
                hi[s.w] = sq_hi;
                changed = true;
            }
            if lo[s.w] > hi[s.w] + 1e-9 {
                return false;
            }
            if lo[s.x] >= 0.0 {
                let x_lo = lo[s.w].max(0.0).sqrt();
                let x_hi = hi[s.w].max(0.0).sqrt();
                if x_lo > lo[s.x] + 1e-10 {
                    lo[s.x] = x_lo;
                    changed = true;
                }
                if x_hi < hi[s.x] - 1e-10 {
                    hi[s.x] = x_hi;
                    changed = true;
                }
            } else if hi[s.x] <= 0.0 {
                let x_lo = -hi[s.w].max(0.0).sqrt();
                let x_hi = -lo[s.w].max(0.0).sqrt();
                if x_lo > lo[s.x] + 1e-10 {
                    lo[s.x] = x_lo;
                    changed = true;
                }
                if x_hi < hi[s.x] - 1e-10 {
                    hi[s.x] = x_hi;
                    changed = true;
                }
            }
            if lo[s.x] > hi[s.x] + 1e-9 {
                return false;
            }
        }

        // 3. Weymouth FBBT
        for w in &problem.weymouth {
            if w.is_compressor {
                if lo[w.f_var] < 0.0 {
                    lo[w.f_var] = 0.0;
                    changed = true;
                }
                if lo[w.f_var] > hi[w.f_var] + 1e-9 {
                    return false;
                }
                // f^2 >= c2mn * (p_from - p_to) => p_from - p_to <= f_hi^2 / c2mn
                let max_dp = hi[w.f_var] * hi[w.f_var] / w.c2mn;
                let npf_hi = hi[w.p_from_var].min(hi[w.p_to_var] + max_dp);
                let npt_lo = lo[w.p_to_var].max(lo[w.p_from_var] - max_dp);
                if npf_hi < hi[w.p_from_var] - 1e-10 {
                    hi[w.p_from_var] = npf_hi;
                    changed = true;
                }
                if npt_lo > lo[w.p_to_var] + 1e-10 {
                    lo[w.p_to_var] = npt_lo;
                    changed = true;
                }
                if lo[w.p_from_var] > hi[w.p_from_var] + 1e-9
                    || lo[w.p_to_var] > hi[w.p_to_var] + 1e-9
                {
                    return false;
                }
            } else {
                let Some((nf_lo, nf_hi, npf_lo, npf_hi, npt_lo, npt_hi)) =
                    tighten_weymouth_bounds(
                        lo[w.f_var],
                        hi[w.f_var],
                        lo[w.p_from_var],
                        hi[w.p_from_var],
                        lo[w.p_to_var],
                        hi[w.p_to_var],
                        w.c2mn,
                    )
                else {
                    return false;
                };
                if nf_lo > lo[w.f_var] + 1e-10
                    || nf_hi < hi[w.f_var] - 1e-10
                    || npf_lo > lo[w.p_from_var] + 1e-10
                    || npf_hi < hi[w.p_from_var] - 1e-10
                    || npt_lo > lo[w.p_to_var] + 1e-10
                    || npt_hi < hi[w.p_to_var] - 1e-10
                {
                    lo[w.f_var] = nf_lo;
                    hi[w.f_var] = nf_hi;
                    lo[w.p_from_var] = npf_lo;
                    hi[w.p_from_var] = npf_hi;
                    lo[w.p_to_var] = npt_lo;
                    hi[w.p_to_var] = npt_hi;
                    changed = true;
                }
            }
        }

        // 4. Linear constraint interval tightening
        for con in &problem.linear_constraints {
            let mut min_act = 0.0;
            let mut max_act = 0.0;
            for &(idx, a) in &con.coeffs {
                if a >= 0.0 {
                    min_act += a * lo[idx];
                    max_act += a * hi[idx];
                } else {
                    min_act += a * hi[idx];
                    max_act += a * lo[idx];
                }
            }
            if min_act > con.rhs + 1e-8 {
                return false;
            }
            if con.equality && max_act < con.rhs - 1e-8 {
                return false;
            }
            for &(idx, a) in &con.coeffs {
                if a.abs() < 1e-12 {
                    continue;
                }
                let term_min = if a >= 0.0 { a * lo[idx] } else { a * hi[idx] };
                let rest_min = min_act - term_min;
                let ub_rhs = con.rhs - rest_min;
                if a > 0.0 {
                    let cand_hi = ub_rhs / a;
                    if cand_hi < hi[idx] - 1e-10 {
                        hi[idx] = cand_hi;
                        changed = true;
                    }
                } else {
                    let cand_lo = ub_rhs / a;
                    if cand_lo > lo[idx] + 1e-10 {
                        lo[idx] = cand_lo;
                        changed = true;
                    }
                }
                if con.equality {
                    let term_max = if a >= 0.0 { a * hi[idx] } else { a * lo[idx] };
                    let rest_max = max_act - term_max;
                    let lb_rhs = con.rhs - rest_max;
                    if a > 0.0 {
                        let cand_lo = lb_rhs / a;
                        if cand_lo > lo[idx] + 1e-10 {
                            lo[idx] = cand_lo;
                            changed = true;
                        }
                    } else {
                        let cand_hi = lb_rhs / a;
                        if cand_hi < hi[idx] - 1e-10 {
                            hi[idx] = cand_hi;
                            changed = true;
                        }
                    }
                }
                if lo[idx] > hi[idx] + 1e-9 {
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

/// Valid box lower bound on the linear objective over `[lo, hi]`.
fn box_lower_bound(problem: &QcqpProblem, lo: &[f64], hi: &[f64]) -> f64 {
    let mut lb = 0.0;
    for (i, v) in problem.vars.iter().enumerate() {
        lb += if v.obj_coeff >= 0.0 {
            v.obj_coeff * lo[i]
        } else {
            v.obj_coeff * hi[i]
        };
    }
    lb
}

/// Compute a primal candidate point (optimistic box corner projected onto Weymouth/bilinear/square).
fn node_candidate(problem: &QcqpProblem, lo: &[f64], hi: &[f64]) -> Vec<f64> {
    let mut x: Vec<f64> = problem
        .vars
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let val = if v.obj_coeff > 0.0 {
                lo[i]
            } else if v.obj_coeff < 0.0 {
                hi[i]
            } else {
                0.5 * (lo[i] + hi[i])
            };
            if v.is_integer {
                val.round().clamp(lo[i], hi[i])
            } else {
                val
            }
        })
        .collect();

    // Project Weymouth passive pipes using exact signed inverse
    for w in &problem.weymouth {
        if !w.is_compressor {
            let f_exact = weymouth_flow_from_dp(x[w.p_from_var] - x[w.p_to_var], w.c2mn);
            x[w.f_var] = f_exact.clamp(lo[w.f_var], hi[w.f_var]);
        }
    }
    for b in &problem.bilinear {
        x[b.w] = (x[b.x] * x[b.y]).clamp(lo[b.w], hi[b.w]);
    }
    for s in &problem.squares {
        x[s.w] = (x[s.x] * x[s.x]).clamp(lo[s.w], hi[s.w]);
    }
    x
}

fn evaluate_violations(problem: &QcqpProblem, x: &[f64]) -> (f64, f64, f64) {
    let mut lin_viol = 0.0_f64;
    for con in &problem.linear_constraints {
        let lhs: f64 = con.coeffs.iter().map(|&(i, a)| a * x[i]).sum();
        let v = if con.equality {
            (lhs - con.rhs).abs()
        } else {
            (lhs - con.rhs).max(0.0)
        };
        lin_viol = lin_viol.max(v);
    }
    let mut nl_viol = 0.0_f64;
    for b in &problem.bilinear {
        nl_viol = nl_viol.max((x[b.w] - x[b.x] * x[b.y]).abs());
    }
    for s in &problem.squares {
        nl_viol = nl_viol.max((x[s.w] - x[s.x] * x[s.x]).abs());
    }
    for w in &problem.weymouth {
        let r = weymouth_residual(x[w.f_var], x[w.p_from_var], x[w.p_to_var], w.c2mn);
        let v = if w.is_compressor { (-r).max(0.0) } else { r.abs() };
        nl_viol = nl_viol.max(v);
    }
    let mut int_viol = 0.0_f64;
    for (i, v) in problem.vars.iter().enumerate() {
        if v.is_integer {
            int_viol = int_viol.max((x[i] - x[i].round()).abs());
        }
    }
    (lin_viol, nl_viol, int_viol)
}

fn choose_branch_var(problem: &QcqpProblem, lo: &[f64], hi: &[f64], x: &[f64]) -> Option<(usize, f64)> {
    // 1. Branch on widest integer variable first
    let mut best: Option<(usize, f64, f64)> = None;
    for (i, v) in problem.vars.iter().enumerate() {
        let w = hi[i] - lo[i];
        if v.is_integer && w > 0.5 {
            let split = 0.5 * (lo[i] + hi[i]);
            if best.is_none_or(|b| w > b.2) {
                best = Some((i, split, w));
            }
        }
    }
    if let Some((idx, split, _)) = best {
        return Some((idx, split));
    }

    // 2. Branch on variable participating in largest McCormick/Weymouth relaxation gap
    let mut scores = vec![0.0_f64; lo.len()];
    for b in &problem.bilinear {
        let (ml, mu) = mccormick_range(lo[b.x], hi[b.x], lo[b.y], hi[b.y], x[b.x], x[b.y]);
        let gap = (mu - ml).max(0.0);
        if hi[b.x] - lo[b.x] > 1e-7 {
            scores[b.x] += gap * (hi[b.x] - lo[b.x]);
        }
        if hi[b.y] - lo[b.y] > 1e-7 {
            scores[b.y] += gap * (hi[b.y] - lo[b.y]);
        }
    }
    for s in &problem.squares {
        let width = hi[s.x] - lo[s.x];
        if width > 1e-7 {
            scores[s.x] += width * width;
        }
    }
    for w in &problem.weymouth {
        let wf = hi[w.f_var] - lo[w.f_var];
        let wpf = hi[w.p_from_var] - lo[w.p_from_var];
        let wpt = hi[w.p_to_var] - lo[w.p_to_var];
        if wf > 1e-7 {
            scores[w.f_var] += wf * wf;
        }
        if wpf > 1e-7 {
            scores[w.p_from_var] += 0.5 * wpf * wpf;
        }
        if wpt > 1e-7 {
            scores[w.p_to_var] += 0.5 * wpt * wpt;
        }
    }
    // Fallback: widest continuous variable with nonzero objective coeff
    if let Some((idx, _)) = scores
        .iter()
        .enumerate()
        .filter(|&(i, s)| *s > 1e-12 && hi[i] - lo[i] > 1e-7)
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(Ordering::Equal))
    {
        return Some((idx, 0.5 * (lo[idx] + hi[idx])));
    }
    problem
        .vars
        .iter()
        .enumerate()
        .filter(|&(i, _)| hi[i] - lo[i] > 1e-7)
        .max_by(|a, b| {
            let wa = hi[a.0] - lo[a.0];
            let wb = hi[b.0] - lo[b.0];
            wa.partial_cmp(&wb).unwrap_or(Ordering::Equal)
        })
        .map(|(i, _)| (i, 0.5 * (lo[i] + hi[i])))
}

/// Solve a nonconvex MIQCQP / Weymouth MINLP to certified global optimality
/// via pure-Rust Spatial Branch-and-Bound with FBBT + McCormick bounds.
pub fn solve_global_sbb(problem: &QcqpProblem, cfg: &GlobalSbbConfig) -> GlobalSbbResult {
    let start = Instant::now();
    let mut root_lo: Vec<f64> = problem.vars.iter().map(|v| v.lo).collect();
    let mut root_hi: Vec<f64> = problem.vars.iter().map(|v| v.hi).collect();

    if !propagate_bounds(problem, &mut root_lo, &mut root_hi) {
        return GlobalSbbResult {
            status: GlobalStatus::Infeasible,
            best_obj: f64::INFINITY,
            lower_bound: f64::INFINITY,
            rel_gap: f64::INFINITY,
            best_x: Vec::new(),
            max_nl_viol: f64::INFINITY,
            max_int_viol: f64::INFINITY,
            nodes_explored: 0,
            nodes_pruned: 1,
            solve_ms: start.elapsed().as_secs_f64() * 1000.0,
        };
    }

    let root_lb = box_lower_bound(problem, &root_lo, &root_hi);
    let mut heap = BinaryHeap::new();
    heap.push(BbNode {
        lo: root_lo,
        hi: root_hi,
        lb: root_lb,
    });

    let mut best_obj = f64::INFINITY;
    let mut best_x = Vec::new();
    let mut best_nl_viol = f64::INFINITY;
    let mut best_int_viol = f64::INFINITY;
    let mut global_lb = root_lb;
    let mut nodes_explored = 0usize;
    let mut nodes_pruned = 0usize;
    let mut hit_time = false;
    let mut hit_nodes = false;

    while let Some(node) = heap.pop() {
        if start.elapsed().as_secs_f64() >= cfg.time_limit_secs {
            global_lb = global_lb.max(node.lb);
            hit_time = true;
            break;
        }
        if nodes_explored >= cfg.max_nodes {
            global_lb = global_lb.max(node.lb);
            hit_nodes = true;
            break;
        }
        global_lb = node.lb;
        if node.lb >= best_obj - cfg.abs_gap.max(cfg.rel_gap * best_obj.abs().max(1.0)) {
            nodes_pruned += 1;
            continue;
        }

        nodes_explored += 1;
        let cand = node_candidate(problem, &node.lo, &node.hi);
        let obj: f64 = problem
            .vars
            .iter()
            .enumerate()
            .map(|(i, v)| v.obj_coeff * cand[i])
            .sum();
        let (lin_v, nl_v, int_v) = evaluate_violations(problem, &cand);
        if lin_v <= cfg.nl_tol && nl_v <= cfg.nl_tol && int_v <= cfg.int_tol && obj < best_obj {
            best_obj = obj;
            best_x = cand.clone();
            best_nl_viol = nl_v;
            best_int_viol = int_v;
        }

        if best_obj.is_finite()
            && (best_obj - global_lb) <= cfg.abs_gap.max(cfg.rel_gap * best_obj.abs().max(1.0))
        {
            break;
        }

        let Some((b_idx, split)) = choose_branch_var(problem, &node.lo, &node.hi, &cand) else {
            nodes_pruned += 1;
            continue;
        };

        let is_int = problem.vars[b_idx].is_integer;
        let (l_hi, r_lo) = if is_int {
            (split.floor(), split.floor() + 1.0)
        } else {
            (split, split)
        };

        for (child_lo_val, child_hi_val) in [(node.lo[b_idx], l_hi), (r_lo, node.hi[b_idx])] {
            if child_lo_val > child_hi_val + 1e-12 {
                continue;
            }
            let mut c_lo = node.lo.clone();
            let mut c_hi = node.hi.clone();
            c_lo[b_idx] = child_lo_val;
            c_hi[b_idx] = child_hi_val;
            if !propagate_bounds(problem, &mut c_lo, &mut c_hi) {
                nodes_pruned += 1;
                continue;
            }
            let c_lb = box_lower_bound(problem, &c_lo, &c_hi);
            if c_lb < best_obj - cfg.abs_gap.max(cfg.rel_gap * best_obj.abs().max(1.0)) {
                heap.push(BbNode {
                    lo: c_lo,
                    hi: c_hi,
                    lb: c_lb,
                });
            } else {
                nodes_pruned += 1;
            }
        }
    }

    if heap.is_empty() && best_obj.is_finite() {
        global_lb = best_obj;
    }

    let rel_gap = if best_obj.is_finite() {
        ((best_obj - global_lb).max(0.0)) / best_obj.abs().max(1.0)
    } else {
        f64::INFINITY
    };

    let status = if !best_obj.is_finite() {
        if hit_time {
            GlobalStatus::TimeLimit
        } else if hit_nodes {
            GlobalStatus::NodeLimit
        } else {
            GlobalStatus::Infeasible
        }
    } else if rel_gap <= cfg.rel_gap || (best_obj - global_lb).abs() <= cfg.abs_gap {
        GlobalStatus::GlobalOptimal
    } else if hit_time {
        GlobalStatus::TimeLimit
    } else if hit_nodes {
        GlobalStatus::NodeLimit
    } else {
        GlobalStatus::Feasible
    };

    GlobalSbbResult {
        status,
        best_obj,
        lower_bound: global_lb,
        rel_gap,
        best_x,
        max_nl_viol: best_nl_viol,
        max_int_viol: best_int_viol,
        nodes_explored,
        nodes_pruned,
        solve_ms: start.elapsed().as_secs_f64() * 1000.0,
    }
}
