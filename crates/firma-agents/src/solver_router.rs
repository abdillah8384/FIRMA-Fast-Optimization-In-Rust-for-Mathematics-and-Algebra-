//! Intelligent Meta-Solver Router across all 27 FOSI Solvers (Native Rust, Free/Open-Source, Commercial & GPU).

use serde::{Deserialize, Serialize};

use crate::protocol::{ModelFingerprint, ProblemClass};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SolverCandidate {
    pub solver_id: String,
    pub score: f64,
    pub rationale: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SolverRoutingDecision {
    pub primary_solver: String,
    pub fallback_chain: Vec<String>,
    pub enable_outer_approximation: bool,
    pub recommended_threads: usize,
    pub ranked_candidates: Vec<SolverCandidate>,
}

/// Selects the optimal primary solver and ordered fallback chain from available FOSI solvers.
pub fn route_solver(fp: &ModelFingerprint, available_solvers: &[String]) -> SolverRoutingDecision {
    let has = |id: &str| available_solvers.iter().any(|s| s.eq_ignore_ascii_case(id));
    let mut ranked: Vec<SolverCandidate> = Vec::new();
    let mut enable_oa = false;

    match fp.problem_class {
        ProblemClass::Lp => {
            if fp.n_vars >= 100_000 && fp.n_constraints > 0 && fp.density() < 0.005 {
                if has("cuOpt") || has("NVIDIA_cuOpt") {
                    let gpu_id = if has("cuOpt") { "cuOpt" } else { "NVIDIA_cuOpt" };
                    ranked.push(SolverCandidate {
                        solver_id: gpu_id.into(),
                        score: 98.0,
                        rationale: "Massive sparse LP (>100k vars): GPU-accelerated PDLP/cuOpt ideal.".into(),
                    });
                }
                if has("cuPDLP") || has("cuPDLPx") {
                    let pdlp_id = if has("cuPDLP") { "cuPDLP" } else { "cuPDLPx" };
                    ranked.push(SolverCandidate {
                        solver_id: pdlp_id.into(),
                        score: 97.0,
                        rationale: "Massive sparse LP (>100k vars): open-source MIT CUDA GPU PDHG (cuPDLP/cuPDLPx).".into(),
                    });
                }
                if has("RAHPR_LP") {
                    ranked.push(SolverCandidate {
                        solver_id: "RAHPR_LP".into(),
                        score: 95.0,
                        rationale: "Massive sparse LP: embedded Ruiz-equilibrated Halpern PDHG with Rayon.".into(),
                    });
                }
            }
            if has("Gurobi") {
                ranked.push(SolverCandidate {
                    solver_id: "Gurobi".into(),
                    score: 96.0,
                    rationale: "Commercial barrier/simplex gold standard for LP.".into(),
                });
            }
            if has("HiGHS") {
                ranked.push(SolverCandidate {
                    solver_id: "HiGHS".into(),
                    score: 91.0,
                    rationale: "High-speed in-process C-API dual simplex / IPM.".into(),
                });
            }
            if has("RAHPR_LP") && !ranked.iter().any(|c| c.solver_id == "RAHPR_LP") {
                ranked.push(SolverCandidate {
                    solver_id: "RAHPR_LP".into(),
                    score: 86.0,
                    rationale: "Pure-Rust zero-dependency embedded LP solver.".into(),
                });
            }
            if has("Clp") {
                ranked.push(SolverCandidate {
                    solver_id: "Clp".into(),
                    score: 83.0,
                    rationale: "Open-source COIN-OR Clp LP simplex/barrier solver (EPL-2.0).".into(),
                });
            }
            if has("LPSOLVE") {
                ranked.push(SolverCandidate {
                    solver_id: "LPSOLVE".into(),
                    score: 76.0,
                    rationale: "Open-source lp_solve revised simplex LP solver (LGPL).".into(),
                });
            }
            if has("Clarabel") {
                ranked.push(SolverCandidate {
                    solver_id: "Clarabel".into(),
                    score: 80.0,
                    rationale: "Native Rust interior-point fallback.".into(),
                });
            }
            if has("FIRMA_Native") {
                ranked.push(SolverCandidate {
                    solver_id: "FIRMA_Native".into(),
                    score: 72.0,
                    rationale: "Built-in pure-Rust Simplex fallback.".into(),
                });
            }
            if has("FIRMA_DisjunctiveLP") {
                ranked.push(SolverCandidate {
                    solver_id: "FIRMA_DisjunctiveLP".into(),
                    score: 70.0,
                    rationale: "Embedded pure-Rust non-convex disjunctive linear B&B solver.".into(),
                });
            }
            if has("FIRMA_StochasticDE") {
                ranked.push(SolverCandidate {
                    solver_id: "FIRMA_StochasticDE".into(),
                    score: 68.0,
                    rationale: "Embedded pure-Rust two-stage convex stochastic EV/CVaR solver.".into(),
                });
            }
        }
        ProblemClass::Milp | ProblemClass::Miqp => {
            for (id, score, why) in [
                ("Gurobi", 99.0, "Top-tier commercial branch-and-cut MILP/MIQP solver."),
                ("CPLEX", 96.0, "Enterprise commercial MILP/MIQP solver."),
                ("COPT", 94.0, "High-performance commercial MILP solver."),
                ("HEXALY", 93.0, "Commercial global LP/MILP/MINLP & routing/scheduling optimizer."),
                ("SEEKER", 91.0, "Commercial InsideOpt primal solver for MILP/MINLP/multi-objective."),
                ("HiGHS", 90.0, "Best-in-class open-source in-process MILP solver."),
                ("FIRMA_CPLEX", 89.0, "Native Rust CPLEX-style Presolve + Cover Cuts + Branch-and-Cut solver."),
                ("cuOpt", 88.0, "Open-source Apache-2.0 NVIDIA GPU-accelerated MILP (beta)."),
                ("RAHPR_MILP", 84.0, "Embedded pure-Rust Zero-Copy Delta B&B MILP solver."),
                ("SCIP", 82.0, "AMPL-MP driver fallback for MILP/MIQP."),
                ("FIRMA_MISOCP", 81.5, "Pure-Rust Clarabel.rs Mixed-Integer Conic/QP B&B solver."),
                ("FIRMA_DICOPT", 81.0, "Built-in native Rust DICOPT OA/ER/AP (HiGHS + Ipopt) solver for MIQP."),
                ("FIRMA_MINLP", 80.0, "Built-in OA/ER-P (HiGHS + Ipopt) solver for MIQP."),
                ("SYMPHONY", 79.0, "Open-source COIN-OR parallel MILP branch-and-cut (EPL-2.0)."),
                ("CBC", 77.0, "Open-source COIN-OR Branch-and-Cut MILP (EPL-2.0)."),
                ("Timefold", 75.5, "Open-source Apache-2.0 scheduling and routing (VRP) solver."),
                ("LPSOLVE", 74.0, "Open-source LGPL lp_solve revised simplex & B&B MILP solver."),
                ("FIRMA_Native", 70.0, "Built-in pure-Rust Branch-and-Bound fallback."),
            ] {
                if has(id) {
                    ranked.push(SolverCandidate {
                        solver_id: id.into(),
                        score,
                        rationale: why.into(),
                    });
                }
            }
        }
        ProblemClass::Qp => {
            for (id, score, why) in [
                ("Gurobi", 97.0, "Commercial QP barrier solver."),
                ("Clarabel", 92.0, "Compiled-in native Rust conic QP interior-point solver."),
                ("HiGHS", 89.0, "In-process C-API active-set/IPM QP solver."),
                ("OSQP", 87.0, "Open-source Apache-2.0 ADMM operator-splitting QP solver."),
                ("Ipopt", 85.0, "Nonlinear interior-point fallback for QP."),
            ] {
                if has(id) {
                    ranked.push(SolverCandidate {
                        solver_id: id.into(),
                        score,
                        rationale: why.into(),
                    });
                }
            }
        }
        ProblemClass::Socp | ProblemClass::Sdp => {
            for (id, score, why) in [
                ("MOSEK", 98.0, "Commercial conic interior-point leader for SOCP/SDP."),
                ("Clarabel", 94.0, "Compiled-in Rust interior-point solver with OpenBLAS SDP support."),
                ("Gurobi", 90.0, "Commercial SOCP barrier solver (SOCP only)."),
                ("SCS", 86.0, "Open-source MIT Splitting Conic Solver (ADMM) for LP/SOCP/SDP."),
                ("Ipopt", 82.0, "Nonlinear interior-point fallback for SOCP."),
            ] {
                if (id == "Gurobi" || id == "Ipopt") && fp.problem_class == ProblemClass::Sdp {
                    continue;
                }
                if has(id) {
                    ranked.push(SolverCandidate {
                        solver_id: id.into(),
                        score,
                        rationale: why.into(),
                    });
                }
            }
        }
        ProblemClass::Misocp => {
            enable_oa = true;
            for (id, score, why) in [
                ("MOSEK", 97.0, "Native commercial MISOCP branch-and-bound."),
                ("Gurobi", 96.0, "Native commercial MISOCP solver."),
                ("FIRMA_MISOCP", 92.0, "Pure-Rust Clarabel.rs Mixed-Integer Conic/SDP Branch-and-Bound."),
                ("FIRMA_CPLEX", 90.0, "Native Rust CPLEX-style Presolve + Conic/MIP Branch-and-Cut."),
                ("HiGHS", 88.0, "Outer-Approximation polyhedral tangent bridge -> HiGHS MILP."),
            ] {
                if has(id) {
                    ranked.push(SolverCandidate {
                        solver_id: id.into(),
                        score,
                        rationale: why.into(),
                    });
                }
            }
        }
        ProblemClass::Nlp => {
            for (id, score, why) in [
                ("KNITRO", 97.0, "Commercial large-scale NLP interior-point / SQP."),
                ("MadNLP", 95.0, "Open-source MIT GPU/HPC interior-point NLP solver (cuDSS)."),
                ("Ipopt", 94.0, "In-process C-API MUMPS IPM paired with FIRMA SoA batched AD."),
                ("FIRMA_CONOPT", 92.5, "Pure-Rust CONOPT-style Phase-I Feasibility Restoration + ALM-LBFGS NLP."),
                ("FIRMA_ConvexNLP", 92.0, "Embedded pure-Rust convex NLP penalty-continuation Armijo solver (zero external install)."),
                ("FIRMA_MSNLP", 91.5, "Native Rust Multi-Start Halton Global NLP solver (LGO/MSNLP-style)."),
                ("FIRMA_NLPEC", 91.2, "Native Rust Scholtes Homotopy MPEC/Complementarity NLP solver."),
                ("CONOPT", 91.0, "Commercial GRG solver for smooth NLPs."),
            ] {
                if has(id) {
                    ranked.push(SolverCandidate {
                        solver_id: id.into(),
                        score,
                        rationale: why.into(),
                    });
                }
            }
        }
        ProblemClass::Minlp => {
            for (id, score, why) in [
                ("BARON", 97.0, "Global deterministic MINLP branch-and-reduce."),
                ("HEXALY", 94.0, "Commercial global MINLP, routing, and scheduling optimizer."),
                ("SCIP", 92.0, "Spatial branch-and-bound MINLP solver."),
                ("SEEKER", 91.5, "Commercial InsideOpt primal MINLP & multi-objective solver."),
                ("FIRMA_GlobalSBB", 91.0, "Embedded pure-Rust global Spatial B&B with McCormick envelopes & Weymouth FBBT (zero external install)."),
                ("Couenne", 90.0, "Open-source COIN-OR global nonconvex MINLP spatial B&B (EPL-2.0)."),
                ("SHOT", 89.0, "Extended supporting hyperplane convex MINLP solver."),
                ("FIRMA_ESH", 88.5, "Embedded pure-Rust Extended Supporting Hyperplane (SHOT-style) MINLP solver."),
                ("FIRMA_ECP", 88.0, "Embedded pure-Rust Extended Cutting Plane (ALPHAECP-style) MINLP solver."),
                ("FIRMA_DICOPT", 87.5, "Built-in native Rust DICOPT OA/ER/AP MINLP solver (HiGHS MILP + Ipopt NLP, nonconvex stop-on-worsening)."),
                ("FIRMA_SBB", 87.2, "Built-in native Rust SBB Nonlinear Branch-and-Bound MINLP solver."),
                ("FIRMA_NLPEC", 87.1, "Built-in native Rust Scholtes Homotopy MPEC/MINLP solver."),
                ("FIRMA_MINLP", 87.0, "Built-in native OA/ER-P MINLP solver (HiGHS MILP + Ipopt NLP, zero external install)."),
                ("Bonmin", 85.0, "Open-source COIN-OR convex MINLP solver (EPL-2.0) via MP driver."),
                ("Timefold", 75.0, "Open-source Apache-2.0 constraint solver for scheduling & routing."),
            ] {
                if has(id) {
                    ranked.push(SolverCandidate {
                        solver_id: id.into(),
                        score,
                        rationale: why.into(),
                    });
                }
            }
        }
    }

    ranked.sort_by(|a, b| b.score.total_cmp(&a.score));

    let primary = ranked
        .first()
        .map(|c| c.solver_id.clone())
        .unwrap_or_else(|| {
            if matches!(fp.problem_class, ProblemClass::Lp | ProblemClass::Milp) {
                "FIRMA_Native".to_string()
            } else {
                "NONE_AVAILABLE".to_string()
            }
        });
    let fallback_chain = ranked.iter().skip(1).map(|c| c.solver_id.clone()).collect();
    let recommended_threads = if fp.n_vars >= 20_000 || fp.decomposable_blocks > 1 {
        8
    } else {
        4
    };

    SolverRoutingDecision {
        primary_solver: primary,
        fallback_chain,
        enable_outer_approximation: enable_oa,
        recommended_threads,
        ranked_candidates: ranked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_massive_sparse_lp_to_rahpr_when_no_gpu() {
        let fp = ModelFingerprint {
            model_name: "GridLP".into(),
            problem_class: ProblemClass::Lp,
            n_vars: 250_000,
            n_integer_vars: 0,
            n_constraints: 120_000,
            nnz: 600_000,
            n_soc_cones: 0,
            n_psd_cones: 0,
            is_convex: true,
            decomposable_blocks: 4,
        };
        let avail = vec!["RAHPR_LP".into(), "HiGHS".into(), "Clarabel".into()];
        let dec = route_solver(&fp, &avail);
        assert_eq!(dec.primary_solver, "RAHPR_LP");
        assert!(dec.fallback_chain.contains(&"HiGHS".to_string()));
    }

    #[test]
    fn does_not_fallback_to_native_for_sdp() {
        let fp = ModelFingerprint {
            model_name: "TestSDP".into(),
            problem_class: ProblemClass::Sdp,
            n_vars: 10,
            n_integer_vars: 0,
            n_constraints: 5,
            nnz: 10,
            n_soc_cones: 0,
            n_psd_cones: 1,
            is_convex: true,
            decomposable_blocks: 1,
        };
        let dec = route_solver(&fp, &[]);
        assert_eq!(dec.primary_solver, "NONE_AVAILABLE");
    }

    #[test]
    fn routes_minlp_to_firma_minlp_without_external_solvers() {
        let fp = ModelFingerprint {
            model_name: "PowerGasNexus_MINLP".into(),
            problem_class: ProblemClass::Minlp,
            n_vars: 500,
            n_integer_vars: 120,
            n_constraints: 600,
            nnz: 2400,
            n_soc_cones: 0,
            n_psd_cones: 0,
            is_convex: false,
            decomposable_blocks: 1,
        };
        let avail = vec![
            "HiGHS".into(),
            "Ipopt".into(),
            "Clarabel".into(),
            "RAHPR_LP".into(),
            "RAHPR_MILP".into(),
            "FIRMA_MINLP".into(),
        ];
        let dec = route_solver(&fp, &avail);
        assert_eq!(dec.primary_solver, "FIRMA_MINLP");
    }
}
