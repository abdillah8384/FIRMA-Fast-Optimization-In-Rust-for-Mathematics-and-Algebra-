//! Exact McCormick bilinear envelopes, quadratic secant/tangent relaxations,
//! and Feasibility-Based Bound Tightening (FBBT) for Weymouth gas equations.

use serde::{Deserialize, Serialize};

/// One linear inequality `sum(coeffs[i] * x[i]) <= rhs`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinearCut {
    pub coeffs: Vec<(usize, f64)>,
    pub rhs: f64,
    pub label: String,
}

/// The four exact McCormick linear relaxation inequalities for `w = x * y`
/// over `[x_lo, x_hi] × [y_lo, y_hi]`:
/// - `w >= y_lo * x + x_lo * y - x_lo * y_lo`
/// - `w >= y_hi * x + x_hi * y - x_hi * y_hi`
/// - `w <= y_hi * x + x_lo * y - x_lo * y_hi`
/// - `w <= y_lo * x + x_hi * y - x_hi * y_lo`
pub fn mccormick_bilinear_cuts(
    x_idx: usize,
    y_idx: usize,
    w_idx: usize,
    x_lo: f64,
    x_hi: f64,
    y_lo: f64,
    y_hi: f64,
) -> Vec<LinearCut> {
    vec![
        LinearCut {
            coeffs: vec![(y_idx, x_lo), (x_idx, y_lo), (w_idx, -1.0)],
            rhs: x_lo * y_lo,
            label: "mc_lo1".into(),
        },
        LinearCut {
            coeffs: vec![(y_idx, x_hi), (x_idx, y_hi), (w_idx, -1.0)],
            rhs: x_hi * y_hi,
            label: "mc_lo2".into(),
        },
        LinearCut {
            coeffs: vec![(w_idx, 1.0), (x_idx, -y_hi), (y_idx, -x_lo)],
            rhs: -x_lo * y_hi,
            label: "mc_hi1".into(),
        },
        LinearCut {
            coeffs: vec![(w_idx, 1.0), (x_idx, -y_lo), (y_idx, -x_hi)],
            rhs: -x_hi * y_lo,
            label: "mc_hi2".into(),
        },
    ]
}

/// Exact convex/concave outer relaxation for `w = x^2` over `[lo, hi]`:
/// - 1 secant upper bound: `w - (lo + hi) * x <= -lo * hi`
/// - `n_tangents` supporting lower-bound tangents: `2 * xk * x - w <= xk^2`
pub fn univariate_square_cuts(
    x_idx: usize,
    w_idx: usize,
    lo: f64,
    hi: f64,
    n_tangents: usize,
) -> Vec<LinearCut> {
    let mut cuts = Vec::with_capacity(1 + n_tangents.max(1));
    // Concave overestimator (secant)
    cuts.push(LinearCut {
        coeffs: vec![(w_idx, 1.0), (x_idx, -(lo + hi))],
        rhs: -lo * hi,
        label: "sq_secant".into(),
    });
    // Convex underestimators (supporting tangents)
    let nt = n_tangents.max(1);
    for k in 0..nt {
        let frac = (k as f64 + 0.5) / (nt as f64);
        let xk = lo + frac * (hi - lo);
        cuts.push(LinearCut {
            coeffs: vec![(x_idx, 2.0 * xk), (w_idx, -1.0)],
            rhs: xk * xk,
            label: format!("sq_tangent_{k}"),
        });
    }
    cuts
}

/// Signed quadratic Weymouth residual:
/// `f * |f| - c2mn * (p_from - p_to)` (for passive pipelines, exact = 0).
#[inline]
pub fn weymouth_residual(f: f64, p_from: f64, p_to: f64, c2mn: f64) -> f64 {
    f * f.abs() - c2mn * (p_from - p_to)
}

/// Exact signed inverse of `f * |f| = c2mn * dp`.
#[inline]
pub fn weymouth_flow_from_dp(dp: f64, c2mn: f64) -> f64 {
    if c2mn <= 0.0 || dp == 0.0 {
        return 0.0;
    }
    dp.signum() * (c2mn * dp.abs()).sqrt()
}

/// Tightened `(f_lo, f_hi, p_from_lo, p_from_hi, p_to_lo, p_to_hi)` using
/// Feasibility-Based Bound Tightening (FBBT) on the passive Weymouth equation
/// `f * |f| == c2mn * (p_from - p_to)`.
pub fn tighten_weymouth_bounds(
    f_lo: f64,
    f_hi: f64,
    p_from_lo: f64,
    p_from_hi: f64,
    p_to_lo: f64,
    p_to_hi: f64,
    c2mn: f64,
) -> Option<(f64, f64, f64, f64, f64, f64)> {
    if c2mn <= 0.0 {
        return None;
    }
    // 1. Propagate pressure bounds -> flow bounds
    let dp_lo = p_from_lo - p_to_hi;
    let dp_hi = p_from_hi - p_to_lo;
    let nf_lo = f_lo.max(weymouth_flow_from_dp(dp_lo, c2mn));
    let nf_hi = f_hi.min(weymouth_flow_from_dp(dp_hi, c2mn));
    if nf_lo > nf_hi + 1e-9 {
        return None;
    }
    let nf_lo = nf_lo.min(nf_hi);

    // 2. Propagate flow bounds -> pressure bounds
    let q_lo = nf_lo * nf_lo.abs() / c2mn;
    let q_hi = nf_hi * nf_hi.abs() / c2mn;
    let npf_lo = p_from_lo.max(p_to_lo + q_lo);
    let npf_hi = p_from_hi.min(p_to_hi + q_hi);
    if npf_lo > npf_hi + 1e-9 {
        return None;
    }
    let npt_lo = p_to_lo.max(npf_lo - q_hi);
    let npt_hi = p_to_hi.min(npf_hi - q_lo);
    if npt_lo > npt_hi + 1e-9 {
        return None;
    }

    Some((
        nf_lo,
        nf_hi,
        npf_lo.min(npf_hi),
        npf_hi,
        npt_lo.min(npt_hi),
        npt_hi,
    ))
}

/// Evaluate exact McCormick envelope lower/upper bound on `w = x * y`.
pub fn mccormick_range(x_lo: f64, x_hi: f64, y_lo: f64, y_hi: f64, x: f64, y: f64) -> (f64, f64) {
    let lb = (y_lo * x + x_lo * y - x_lo * y_lo).max(y_hi * x + x_hi * y - x_hi * y_hi);
    let ub = (y_hi * x + x_lo * y - x_lo * y_hi).min(y_lo * x + x_hi * y - x_hi * y_lo);
    (lb, ub)
}

/// Evaluate exact secant upper & tangent lower bound on `f * |f|` over `[lo, hi]`.
pub fn signed_square_envelope(lo: f64, hi: f64, f: f64, n_tangents: usize) -> (f64, f64) {
    if lo >= 0.0 {
        let sec = (lo + hi) * f - lo * hi;
        let nt = n_tangents.max(1);
        let mut lb = lo * lo;
        for k in 0..nt {
            let xk = lo + ((k as f64 + 0.5) / nt as f64) * (hi - lo);
            lb = lb.max(2.0 * xk * f - xk * xk);
        }
        (lb, sec)
    } else if hi <= 0.0 {
        let (lb_p, ub_p) = signed_square_envelope(-hi, -lo, -f, n_tangents);
        (-ub_p, -lb_p)
    } else {
        // Mixed sign: conservative outer hull across negative & positive branches
        let (_, ub_pos) = signed_square_envelope(0.0, hi, f.max(0.0), n_tangents);
        let (lb_neg, _) = signed_square_envelope(lo, 0.0, f.min(0.0), n_tangents);
        (lb_neg, ub_pos)
    }
}
