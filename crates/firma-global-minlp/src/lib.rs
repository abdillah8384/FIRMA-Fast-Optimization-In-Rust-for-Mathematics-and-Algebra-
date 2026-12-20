//! FIRMA v0.5.0 — Pure-Rust Global Spatial Branch-and-Bound (McCormick/FBBT)
//! and ESH / ECP MINLP Solvers.
//!
//! Covers the core global & convex nonlinear MINLP algorithm families from GAMS
//! (`BARON`/`ANTIGONE`/`SCIP`-style Spatial B&B, `SHOT`-style ESH, `ALPHAECP`-style ECP)
//! directly in pure Rust with zero additional external crate dependencies.

pub mod convex_nlp;
pub mod disjunctive_lin;
pub mod esh_ecp;
pub mod mccormick;
pub mod spatial_bb;
pub mod stochastic;

pub use convex_nlp::{solve_convex_nlp, ConvexNlpConfig, ConvexNlpResult, ConvexNlpStatus};
pub use disjunctive_lin::{
    solve_disjunctive_lp, Disjunction, DisjunctiveLpProblem, DisjunctiveLpResult,
    DisjunctiveStatus, LinIneq,
};
pub use esh_ecp::{
    solve_ecp, solve_esh, CuttingPlaneConfig, CuttingPlaneResult, CuttingPlaneStatus,
    NonlinearOracle,
};
pub use mccormick::{
    mccormick_bilinear_cuts, mccormick_range, signed_square_envelope, tighten_weymouth_bounds,
    univariate_square_cuts, weymouth_flow_from_dp, weymouth_residual, LinearCut,
};
pub use spatial_bb::{
    solve_global_sbb, BilinearConstraint, GlobalSbbConfig, GlobalSbbResult, GlobalStatus,
    GlobalVar, LinearConstraint, QcqpProblem, SquareConstraint, WeymouthConstraint,
};
pub use stochastic::{
    compute_var_cvar, solve_stochastic_de, RecourseScenario, StochasticConfig, StochasticResult,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mccormick_bilinear_envelope_contains_exact_product() {
        let (x_lo, x_hi, y_lo, y_hi) = (-2.0, 5.0, 1.0, 4.0);
        for i in 0..=10 {
            for j in 0..=10 {
                let x = x_lo + (i as f64 / 10.0) * (x_hi - x_lo);
                let y = y_lo + (j as f64 / 10.0) * (y_hi - y_lo);
                let w = x * y;
                let (lb, ub) = mccormick_range(x_lo, x_hi, y_lo, y_hi, x, y);
                assert!(w >= lb - 1e-10, "w={w} < lb={lb}");
                assert!(w <= ub + 1e-10, "w={w} > ub={ub}");
            }
        }
    }

    #[test]
    fn signed_square_envelope_contains_exact_weymouth_curve() {
        let (lo, hi) = (0.0, 100.0);
        for i in 0..=20 {
            let f = lo + (i as f64 / 20.0) * (hi - lo);
            let exact = f * f.abs();
            let (lb, ub) = signed_square_envelope(lo, hi, f, 4);
            assert!(exact >= lb - 1e-9, "exact={exact} < lb={lb}");
            assert!(exact <= ub + 1e-9, "exact={exact} > ub={ub}");
        }
    }

    #[test]
    fn fbbt_tightens_weymouth_flow_and_pressure_bounds() {
        // c2mn = 1.0, p_from in [100, 100], p_to in [36, 75] => dp in [25, 64] => f in [5, 8]
        let (flo, fhi, pflo, pfhi, ptlo, pthi) =
            tighten_weymouth_bounds(-50.0, 50.0, 100.0, 100.0, 36.0, 75.0, 1.0)
                .expect("bounds should be feasible");
        assert!((flo - 5.0).abs() < 1e-9);
        assert!((fhi - 8.0).abs() < 1e-9);
        assert!((pflo - 100.0).abs() < 1e-9);
        assert!((pfhi - 100.0).abs() < 1e-9);
        assert!((ptlo - 36.0).abs() < 1e-9);
        assert!((pthi - 75.0).abs() < 1e-9);
    }

    #[test]
    fn global_sbb_solves_exact_weymouth_pipeline_with_binary_switch() {
        // Minimize gas supply pressure p_from while delivering flow f >= 6.0 through
        // passive pipe f*|f| == 1.0 * (p_from - p_to) with p_to = 64.0 and binary switch z = 1.
        // Exact global optimum: f = 6.0, p_from = 64 + 36 = 100.0, obj = 100.0.
        let problem = QcqpProblem {
            name: "WeymouthExactTest".into(),
            vars: vec![
                GlobalVar {
                    name: "f".into(),
                    lo: 0.0,
                    hi: 20.0,
                    obj_coeff: 0.0,
                    is_integer: false,
                },
                GlobalVar {
                    name: "p_from".into(),
                    lo: 64.0,
                    hi: 200.0,
                    obj_coeff: 1.0,
                    is_integer: false,
                },
                GlobalVar {
                    name: "p_to".into(),
                    lo: 64.0,
                    hi: 64.0,
                    obj_coeff: 0.0,
                    is_integer: false,
                },
                GlobalVar {
                    name: "z".into(),
                    lo: 0.0,
                    hi: 1.0,
                    obj_coeff: 0.0,
                    is_integer: true,
                },
            ],
            linear_constraints: vec![
                // f >= 6.0 => -f <= -6.0
                LinearConstraint {
                    coeffs: vec![(0, -1.0)],
                    rhs: -6.0,
                    equality: false,
                },
                // f <= 20.0 * z => f - 20 z <= 0
                LinearConstraint {
                    coeffs: vec![(0, 1.0), (3, -20.0)],
                    rhs: 0.0,
                    equality: false,
                },
            ],
            bilinear: Vec::new(),
            squares: Vec::new(),
            weymouth: vec![WeymouthConstraint {
                f_var: 0,
                p_from_var: 1,
                p_to_var: 2,
                c2mn: 1.0,
                is_compressor: false,
            }],
        };

        let res = solve_global_sbb(&problem, &GlobalSbbConfig::default());
        assert_eq!(res.status, GlobalStatus::GlobalOptimal);
        assert!((res.best_obj - 100.0).abs() < 1e-2, "got {}", res.best_obj);
        assert!(res.max_nl_viol < 1e-5, "nl_viol={}", res.max_nl_viol);
        assert!(res.max_int_viol < 1e-6);
    }

    struct DiskOracle {
        lo: Vec<f64>,
        hi: Vec<f64>,
    }

    impl NonlinearOracle for DiskOracle {
        fn num_vars(&self) -> usize {
            2
        }
        fn num_constraints(&self) -> usize {
            1
        }
        fn bounds(&self) -> (&[f64], &[f64]) {
            (&self.lo, &self.hi)
        }
        fn objective(&self, x: &[f64]) -> f64 {
            // Minimize -(x0 + x1) over x0^2 + x1^2 <= 1  => opt at (1/sqrt(2), 1/sqrt(2))
            -(x[0] + x[1])
        }
        fn objective_grad(&self, _x: &[f64], out: &mut [f64]) {
            out[0] = -1.0;
            out[1] = -1.0;
        }
        fn constraint(&self, _j: usize, x: &[f64]) -> f64 {
            x[0] * x[0] + x[1] * x[1] - 1.0
        }
        fn constraint_grad(&self, _j: usize, x: &[f64], out: &mut [f64]) {
            out[0] = 2.0 * x[0];
            out[1] = 2.0 * x[1];
        }
    }

    #[test]
    fn ecp_and_esh_solve_convex_quadratic_problem() {
        let oracle = DiskOracle {
            lo: vec![-2.0, -2.0],
            hi: vec![2.0, 2.0],
        };
        let cfg = CuttingPlaneConfig::default();

        let ecp = solve_ecp(&oracle, &[0.0, 0.0], &cfg);
        assert_eq!(ecp.status, CuttingPlaneStatus::Optimal);
        assert!(ecp.max_viol <= cfg.tol);
        assert!((ecp.obj - (-std::f64::consts::SQRT_2)).abs() < 0.05, "ecp obj={}", ecp.obj);

        let esh = solve_esh(&oracle, &[0.0, 0.0], &cfg);
        assert_eq!(esh.status, CuttingPlaneStatus::Optimal);
        assert!(esh.max_viol <= cfg.tol);
        assert!((esh.obj - (-std::f64::consts::SQRT_2)).abs() < 0.05, "esh obj={}", esh.obj);
    }

    #[test]
    fn disjunctive_lp_finds_global_min_across_nonconvex_branches() {
        // min x0  s.t.  x0 in [0, 10] AND (x0 in [6, 9] OR x0 in [2, 4]) => global opt = 2.0
        let problem = DisjunctiveLpProblem {
            name: "TwoIntervalUnion".into(),
            obj: vec![1.0],
            lo: vec![0.0],
            hi: vec![10.0],
            common_constraints: Vec::new(),
            disjunctions: vec![Disjunction {
                name: "union".into(),
                branches: vec![
                    vec![
                        LinIneq { coeffs: vec![(0, -1.0)], rhs: -6.0 },
                        LinIneq { coeffs: vec![(0, 1.0)], rhs: 9.0 },
                    ],
                    vec![
                        LinIneq { coeffs: vec![(0, -1.0)], rhs: -2.0 },
                        LinIneq { coeffs: vec![(0, 1.0)], rhs: 4.0 },
                    ],
                ],
            }],
        };
        let res = solve_disjunctive_lp(&problem);
        assert_eq!(res.status, DisjunctiveStatus::GlobalOptimal);
        assert!((res.best_obj - 2.0).abs() < 1e-4, "got {}", res.best_obj);
        assert_eq!(res.chosen_branches, vec![1]);
    }

    #[test]
    fn convex_nlp_solves_smooth_quadratic_disk_problem() {
        let oracle = DiskOracle {
            lo: vec![-2.0, -2.0],
            hi: vec![2.0, 2.0],
        };
        let res = solve_convex_nlp(&oracle, &[0.0, 0.0], &ConvexNlpConfig::default());
        assert_eq!(res.status, ConvexNlpStatus::Optimal);
        assert!(res.max_viol <= 1e-5, "viol={}", res.max_viol);
        assert!((res.obj - (-std::f64::consts::SQRT_2)).abs() < 1e-3, "obj={}", res.obj);
    }

    struct NewsvendorScenario {
        prob: f64,
        demand: f64,
        shortage_penalty: f64,
        overage_penalty: f64,
    }

    impl RecourseScenario for NewsvendorScenario {
        fn probability(&self) -> f64 {
            self.prob
        }
        fn eval_with_subgrad(&self, x: &[f64], sub: &mut [f64]) -> f64 {
            let diff = self.demand - x[0];
            if diff >= 0.0 {
                sub[0] = -self.shortage_penalty;
                self.shortage_penalty * diff
            } else {
                sub[0] = self.overage_penalty;
                self.overage_penalty * (-diff)
            }
        }
    }

    #[test]
    fn stochastic_de_solves_expected_value_and_cvar_newsvendor() {
        let scenarios = vec![
            NewsvendorScenario { prob: 0.5, demand: 10.0, shortage_penalty: 4.0, overage_penalty: 1.0 },
            NewsvendorScenario { prob: 0.5, demand: 20.0, shortage_penalty: 4.0, overage_penalty: 1.0 },
        ];
        // Risk-neutral optimal order quantity = 20.0 (since shortage 4 > overage 1)
        let ev = solve_stochastic_de(
            &[0.0],
            &[0.0],
            &[30.0],
            &scenarios,
            &StochasticConfig {
                risk_weight: 0.0,
                cvar_alpha: 0.5,
                max_iters: 400,
                step_size: 1.0,
            },
        );
        assert!((ev.x[0] - 20.0).abs() < 0.5, "ev x={}", ev.x[0]);

        // Verify CVaR >= VaR >= expected recourse for any valid distribution
        let (_, cvar) = compute_var_cvar(&[(0.5, 5.0), (0.5, 25.0)], 0.5);
        assert!(cvar >= 25.0 - 1e-9);
    }
}
