//! FIRMA v0.4.1 — Native Rust Algebraic Mathematical Optimization CLI (`firmac.exe`)
//! Fast Optimization in Rust for Mathematics and Algebra
//! Copyright © 2026 Muhammad Abdillah. Licensed under the MIT License.

use std::io::{self, BufRead, Read, Write};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_MCP_STDIN_BYTES: u64 = 1_048_576;

fn print_json_result(res: Result<String, serde_json::Error>) {
    match res {
        Ok(s) => println!("{s}"),
        Err(e) => eprintln!("JSON serialization error: {e}"),
    }
}

fn current_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(1_797_000_000)
}

use clap::{Parser, Subcommand};
use firma_agents::{
    diagnose_and_plan_repair, handle_mcp_v4_jsonrpc, route_solver, AgentOrchestrator,
    ConstraintTag, GuardrailPolicy, IisConflict, LicenseCertificate, LicenseGuard, LicenseTier,
    ModelFingerprint, OrchestratorConfig, ProblemClass, SolveTelemetry,
};
use firma_bilevel::{
    analyze_bilevel_problem, BilevelMode, BilevelOptions, LinearBilevelProblem,
    NodeRelaxationValues, ObjSense, RowSense, VariableSpec,
};

#[derive(Parser)]
#[command(
    name = "firmac",
    version = env!("CARGO_PKG_VERSION"),
    about = "FIRMA v0.5.0 — Fast Optimization in Rust for Mathematics and Algebra\nCopyright (c) 2026 Muhammad Abdillah — Electrical Engineering Study Program, Universitas Pertamina"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Display FIRMA v0.4.1 product, license & solver ecosystem info
    Info,
    /// Run a verified pipeline demonstration (Security -> Router -> QA Gate -> Executive Report)
    PipelineDemo {
        #[arg(long, default_value = "UnitCommitment_v040")]
        model: String,
        #[arg(long, default_value = "executive")]
        audience: String,
    },
    /// Select optimal solver & fallback chain across all FOSI solvers (free, commercial & GPU)
    Route {
        /// Problem class: LP, MILP, QP, MIQP, SOCP, MISOCP, SDP, NLP, MINLP
        #[arg(long, default_value = "MILP")]
        class: String,
        #[arg(long, default_value_t = 5000)]
        vars: usize,
        #[arg(long, default_value_t = 2500)]
        constraints: usize,
        #[arg(long, default_value_t = 15000)]
        nnz: usize,
    },
    /// Demonstrate IIS infeasibility diagnosis & @hard/@soft elastic repair guardrails
    DiagnoseIis {
        /// Include only @hard constraints to test mandatory HITL escalation
        #[arg(long, default_value_t = false)]
        hard_only: bool,
    },
    /// Process a single MCP JSON-RPC 2.0 request from stdin (`firma-engine-mcp`)
    Mcp,
    /// Show comparison vs Pyomo, JuMP, AIMMS, AMPL, GAMS, PuLP, or MATLAB
    CompareSyntax {
        #[arg(default_value = "GAMS")]
        target: String,
    },
    /// Run Big-M-free Complementarity B&B bilevel analysis demo (adapted from Beers)
    BilevelDemo {
        /// Disable bilevel presolve to compare Δk pair reduction
        #[arg(long, default_value_t = false)]
        no_presolve: bool,
    },
}

fn parse_class(s: &str) -> ProblemClass {
    match s.to_ascii_uppercase().as_str() {
        "LP" => ProblemClass::Lp,
        "MILP" => ProblemClass::Milp,
        "QP" => ProblemClass::Qp,
        "MIQP" => ProblemClass::Miqp,
        "SOCP" => ProblemClass::Socp,
        "MISOCP" => ProblemClass::Misocp,
        "SDP" => ProblemClass::Sdp,
        "NLP" => ProblemClass::Nlp,
        "MINLP" => ProblemClass::Minlp,
        _ => ProblemClass::Milp,
    }
}

fn run_interactive_console() {
    let stdin = io::stdin();
    loop {
        println!("\n======================================================================");
        println!("  FIRMA v0.4.1");
        println!("  Fast Optimization in Rust for Mathematics and Algebra");
        println!("======================================================================");
        println!("  [1] Product, License & Solver Ecosystem Info");
        println!("  [2] Run Verified Pipeline Demo (Security -> Router -> QA -> Report)");
        println!("  [3] FOSI Meta-Router (Free, Commercial & GPU Solvers)");
        println!("  [4] IIS Infeasibility Diagnosis & @hard/@soft Guardrail Demo");
        println!("  [5] Platform Comparison (vs Pyomo, JuMP, AIMMS, AMPL, GAMS, PuLP)");
        println!("  [6] Bilevel Big-M-Free Complementarity B&B Demo (Beers Framework)");
        println!("  [0] Exit");
        print!("\nSelect option [0-6]: ");
        let _ = io::stdout().flush();

        let mut choice = String::new();
        if stdin.lock().read_line(&mut choice).is_err() {
            break;
        }
        match choice.trim() {
            "1" => dispatch(Commands::Info),
            "2" => dispatch(Commands::PipelineDemo {
                model: "UnitCommitment_v040".into(),
                audience: "executive".into(),
            }),
            "3" => dispatch(Commands::Route {
                class: "MILP".into(),
                vars: 10_000,
                constraints: 5_000,
                nnz: 30_000,
            }),
            "4" => dispatch(Commands::DiagnoseIis { hard_only: false }),
            "5" => dispatch(Commands::CompareSyntax {
                target: "Pyomo, JuMP, AIMMS, AMPL, GAMS, PuLP".into(),
            }),
            "6" => dispatch(Commands::BilevelDemo { no_presolve: false }),
            "0" | "q" | "exit" => break,
            _ => println!("Unknown option. Please enter 0-6."),
        }
    }
}

fn main() {
    let cli = Cli::parse();
    match cli.cmd {
        Some(cmd) => dispatch(cmd),
        None => run_interactive_console(),
    }
}

fn dispatch(cmd: Commands) {
    match cmd {
        Commands::Info => {
            println!("FIRMA v0.4.1");
            println!("Name    : Fast Optimization in Rust for Mathematics and Algebra");
            println!("Author  : Muhammad Abdillah — Electrical Engineering, Universitas Pertamina");
            println!("License : MIT");
            println!("Native  : RAHPR_LP, RAHPR_MILP, Rust_MIP_MIQP, Rust_NLP, Rust_Global_NLP, Rust_MPEC_NLP, Rust_MINLP_OA, Rust_MINLP_BB, Rust_MINLP_ECP, Rust_MINLP_ESH, Rust_Global_MINLP, Rust_Stochastic, FIRMA_MISOCP, FIRMA_MINLP, Clarabel, FIRMA_Native");
            println!("Free/OS : HiGHS, Ipopt, SCIP, CBC, Clp, SYMPHONY, GLPK, Bonmin, Couenne, SCS, OSQP");
            println!("GPU     : NVIDIA cuOpt (Apache-2.0), cuPDLP / cuPDLPx (MIT), MadNLP (MIT)");
            println!("Comml.  : Gurobi, CPLEX, Xpress, COPT, MOSEK, KNITRO");
        }
        Commands::PipelineDemo { model, audience } => {
            let now_epoch = current_epoch_secs();
            let cert = LicenseCertificate {
                license_id: "FIRMA-ENT-2026-DEMO".into(),
                customer: "FIRMA Evaluation".into(),
                tier: LicenseTier::Enterprise,
                max_seats: 10,
                max_cores: 64,
                expires_epoch: now_epoch.saturating_add(86_400 * 365),
                ed25519_signature_hex: "f".repeat(128),
            };
            let guard = match LicenseGuard::verify(cert, now_epoch) {
                Ok(g) => g,
                Err(e) => {
                    eprintln!("Demo license verification failed: {e}");
                    return;
                }
            };
            let fp = ModelFingerprint {
                model_name: model,
                problem_class: ProblemClass::Milp,
                n_vars: 48,
                n_integer_vars: 24,
                n_constraints: 72,
                nnz: 192,
                n_soc_cones: 0,
                n_psd_cones: 0,
                is_convex: false,
                decomposable_blocks: 1,
            };
            let tel = SolveTelemetry {
                solver_id: "HiGHS".into(),
                status: "Optimal".into(),
                objective: Some(51420.0),
                primal_residual: 1.2e-10,
                dual_residual: 2.5e-10,
                integrality_violation: 0.0,
                mip_gap: 0.0,
                solve_ms: 3.85,
            };
            let orch = AgentOrchestrator::new(OrchestratorConfig {
                audience,
                ..Default::default()
            });
            let avail = vec!["HiGHS".into(), "RAHPR_MILP".into(), "Clarabel".into()];
            match orch.evaluate_run("run-demo-001", &guard, &fp, &avail, &tel, &[], GuardrailPolicy::default()) {
                Ok(out) => {
                    println!("{}", out.executive_report);
                    println!("\n--- Verified Blackboard JSON ---");
                    print_json_result(serde_json::to_string_pretty(&out));
                }
                Err(e) => eprintln!("License/Pipeline error: {e}"),
            }
        }
        Commands::Route {
            class,
            vars,
            constraints,
            nnz,
        } => {
            let pclass = parse_class(&class);
            let fp = ModelFingerprint {
                model_name: "CLI_Query".into(),
                problem_class: pclass,
                n_vars: vars,
                n_integer_vars: if matches!(pclass, ProblemClass::Milp | ProblemClass::Miqp | ProblemClass::Misocp | ProblemClass::Minlp) { vars / 2 } else { 0 },
                n_constraints: constraints,
                nnz,
                n_soc_cones: usize::from(matches!(pclass, ProblemClass::Socp | ProblemClass::Misocp)),
                n_psd_cones: usize::from(matches!(pclass, ProblemClass::Sdp)),
                is_convex: !matches!(pclass, ProblemClass::Milp | ProblemClass::Miqp | ProblemClass::Minlp),
                decomposable_blocks: 1,
            };
            let avail: Vec<String> = [
                "RAHPR_LP", "RAHPR_MILP", "Rust_MIP_MIQP", "Rust_NLP", "Rust_Global_NLP",
                "Rust_MPEC_NLP", "Rust_MINLP_OA", "Rust_MINLP_BB", "Rust_MINLP_ECP",
                "Rust_MINLP_ESH", "Rust_Global_MINLP", "Rust_Stochastic", "FIRMA_MISOCP",
                "FIRMA_MINLP", "Clarabel", "HiGHS", "Ipopt", "Gurobi", "MOSEK",
                "SCIP", "CBC", "Clp", "SYMPHONY", "Bonmin", "Couenne", "SCS", "OSQP",
                "cuOpt", "cuPDLP", "MadNLP",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect();
            let decision = route_solver(&fp, &avail);
            print_json_result(serde_json::to_string_pretty(&decision));
        }
        Commands::DiagnoseIis { hard_only } => {
            let mut conflicts = vec![IisConflict {
                constraint_name: "PowerBalance".into(),
                tag: ConstraintTag::Hard,
                nominal_rhs: 410.0,
                observed_violation: 15.0,
            }];
            if !hard_only {
                conflicts.push(IisConflict {
                    constraint_name: "RampUp".into(),
                    tag: ConstraintTag::Soft { penalty_weight: 250 },
                    nominal_rhs: 70.0,
                    observed_violation: 4.5,
                });
            }
            let plan = diagnose_and_plan_repair(
                &conflicts,
                &["RampUp".into()],
                &GuardrailPolicy::default(),
            );
            print_json_result(serde_json::to_string_pretty(&plan));
        }
        Commands::Mcp => {
            let mut buf = String::new();
            if let Err(e) = io::stdin().take(MAX_MCP_STDIN_BYTES).read_to_string(&mut buf) {
                let err_resp = serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": serde_json::Value::Null,
                    "error": { "code": -32700, "message": format!("Failed to read stdin: {e}") }
                });
                print_json_result(serde_json::to_string_pretty(&err_resp));
                return;
            }
            let req: serde_json::Value = match serde_json::from_str(&buf) {
                Ok(v) => v,
                Err(e) => {
                    let err_resp = serde_json::json!({
                        "jsonrpc": "2.0",
                        "id": serde_json::Value::Null,
                        "error": { "code": -32700, "message": format!("Parse error: {e}") }
                    });
                    print_json_result(serde_json::to_string_pretty(&err_resp));
                    return;
                }
            };
            let resp = handle_mcp_v4_jsonrpc(&req);
            print_json_result(serde_json::to_string_pretty(&resp));
        }
        Commands::CompareSyntax { target } => {
            let req = serde_json::json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {
                    "name": "firma_compare_syntax",
                    "arguments": { "target_language": target }
                }
            });
            let resp = handle_mcp_v4_jsonrpc(&req);
            print_json_result(serde_json::to_string_pretty(&resp));
        }
        Commands::BilevelDemo { no_presolve } => {
            let leader_vars = vec![VariableSpec {
                name: "bid_price".into(),
                lower: 18.0,
                upper: 85.0,
                is_integer: false,
            }];
            let follower_vars = vec![VariableSpec {
                name: "dispatch".into(),
                lower: 0.0,
                upper: 100.0,
                is_integer: false,
            }];
            let mut problem = match LinearBilevelProblem::new(
                "StrategicBidding_BeersKKT",
                BilevelMode::LpLp,
                leader_vars,
                follower_vars,
                vec![0.5],
                vec![-67.0],
                ObjSense::Minimize,
                vec![1.0],
            ) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("Failed to construct bilevel problem: {e}");
                    return;
                }
            };
            if let Err(e) = problem
                .add_follower_row("Cap", vec![0.0], vec![1.0], RowSense::Le, 100.0)
                .and_then(|_| problem.add_follower_row("Req", vec![0.0], vec![1.0], RowSense::Ge, 40.0))
                .and_then(|_| problem.add_follower_row("RedundantCap", vec![0.0], vec![1.0], RowSense::Le, 500.0))
            {
                eprintln!("Failed to add follower row: {e}");
                return;
            }
            let opts = BilevelOptions {
                bilevel_presolve: !no_presolve,
                ..Default::default()
            };
            let relaxation = NodeRelaxationValues {
                primal_slacks: vec![2.5, 10.0, 400.0],
                dual_lambdas: vec![1.5, 0.8, 0.0],
            };
            match analyze_bilevel_problem(&problem, &opts, Some(&relaxation)) {
                Ok(report) => print_json_result(serde_json::to_string_pretty(&report)),
                Err(e) => eprintln!("Bilevel analysis failed: {e}"),
            }
        }
    }
}
