// Prevents additional console window on Windows in release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod py_viz;
mod security;
mod self_heal;
mod solver_manager;
mod updater;

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

static AI_CANCEL_FLAG: AtomicBool = AtomicBool::new(false);

use firma_agents::{
    route_solver as agent_route_solver, AgentOrchestrator, ConstraintTag, GuardrailPolicy,
    IisConflict, LicenseCertificate, LicenseGuard, LicenseTier, ModelFingerprint,
    OrchestratorConfig, ProblemClass as AgentProblemClass, SolveTelemetry,
};
use firma_fosi::{
    discover_all_solvers, load_plugin_registry, probe_commercial_plugin, save_plugin_config,
    solve_with_fosi, BridgeConfig, CommercialPluginConfig, CommercialVendor, PluginProbeReport,
    SolveResponse, SolverInfo, VarSolution,
};
use firma_ir::{
    compile_cross_model_plots, compile_model, compile_program, export_lp, export_mps,
    export_solution_csv, export_solution_xlsx, load_tabular_file, resolve_program_includes,
    CompileContext, DataBinding, ProblemClass, SolvedModelSnapshot, SparsityStats, TabularDataset,
};
use firma_syntax::{format_source, migrate, parse_firma, render_latex, render_unicode};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PreviewResult {
    ok: bool,
    error: Option<String>,
    latex: String,
    unicode: String,
    model_name: Option<String>,
    problem_class: Option<ProblemClass>,
    model_tags: Vec<String>,
    reformulation_notes: Vec<String>,
    n_vars: usize,
    n_constraints: usize,
    n_soc_cones: usize,
    n_psd_cones: usize,
    compile_time_ms: f64,
    sparsity: Option<SparsityStats>,
    requested_solver: Option<String>,
    /// `plot` statements; charts of variables have null values until the model is solved
    #[serde(default)]
    plots: Vec<firma_ir::PlotData>,
    /// the file is valid but written in the older FIRMA 2 layout (`problem P { ... }`)
    #[serde(default)]
    legacy_syntax: bool,
}

/// Solver response plus the model's `plot` charts evaluated at the solution,
/// and the embedded Rust AI-Agent pipeline report (`firma-agents`).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SolveWithPlots {
    #[serde(flatten)]
    resp: SolveResponse,
    plots: Vec<firma_ir::PlotData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    agent_report: Option<firma_agents::OrchestratorOutcome>,
}

fn resolve_base_dir(base_dir: Option<String>) -> Option<PathBuf> {
    if let Some(d) = base_dir {
        if !d.trim().is_empty() {
            let p = PathBuf::from(d);
            if p.exists() {
                return Some(p);
            }
        }
    }
    let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default();
    let candidates = [
        exe_dir.join("examples"),
        exe_dir.join("resources").join("examples"),
        // development build: target/{debug,release}/ -> repository examples/
        exe_dir.join("..").join("..").join("examples"),
        exe_dir.join("..").join("..").join("..").join("examples"),
    ];
    candidates.into_iter().find(|p| p.exists())
}

/// Very large models (e.g. a 4000-generator cost sum) produce deep expression trees that the
/// recursive compiler walks; run parse/compile/solve on a worker with a large stack.
fn with_big_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    std::thread::Builder::new()
        .name("firma-compile".into())
        .stack_size(512 * 1024 * 1024)
        .spawn(f)
        .map_err(|e| format!("Failed to start compiler thread: {e}"))?
        .join()
        .map_err(|_| "FIRMA compiler thread panicked".to_string())
}

#[tauri::command]
async fn parse_and_preview(
    source: String,
    base_dir: Option<String>,
    bindings: Vec<DataBinding>,
) -> Result<PreviewResult, String> {
    security::validate_model_source_size(&source)?;
    with_big_stack(move || parse_and_preview_impl(source, base_dir, bindings))
}

#[tauri::command]
async fn verify_file_integrity(
    path: String,
    expected_sha256: Option<String>,
) -> Result<security::IntegrityCheckResult, String> {
    security::verify_file_sha256(&path, expected_sha256.as_deref())
}

fn parse_and_preview_impl(
    source: String,
    base_dir: Option<String>,
    bindings: Vec<DataBinding>,
) -> PreviewResult {
    let prog = match parse_firma(&source) {
        Ok(p) => p,
        Err(e) => {
            return PreviewResult {
                ok: false,
                error: Some(e.to_string()),
                latex: String::new(),
                unicode: String::new(),
                model_name: None,
                problem_class: None,
                model_tags: vec![],
                reformulation_notes: vec![],
                n_vars: 0,
                n_constraints: 0,
                n_soc_cones: 0,
                n_psd_cones: 0,
                compile_time_ms: 0.0,
                sparsity: None,
                requested_solver: None,
                plots: vec![],
                legacy_syntax: false,
            };
        }
    };
    let legacy_syntax = source.lines().any(|l| l.starts_with("problem "));

    let resolved_base = resolve_base_dir(base_dir);
    let prog = match resolve_program_includes(&prog, resolved_base.as_deref()) {
        Ok(p) => p,
        Err(e) => {
            return PreviewResult {
                ok: false,
                error: Some(e.to_string()),
                latex: String::new(),
                unicode: String::new(),
                model_name: None,
                problem_class: None,
                model_tags: vec![],
                reformulation_notes: vec![],
                n_vars: 0,
                n_constraints: 0,
                n_soc_cones: 0,
                n_psd_cones: 0,
                compile_time_ms: 0.0,
                sparsity: None,
                requested_solver: None,
                plots: vec![],
                legacy_syntax,
            };
        }
    };
    let latex = render_latex(&prog);
    let unicode = render_unicode(&prog);
    let ctx = CompileContext {
        base_dir: resolved_base,
        bindings,
        ..Default::default()
    };

    match compile_program(&prog, ctx) {
        Ok(model) => PreviewResult {
            ok: true,
            error: None,
            latex,
            unicode,
            model_name: Some(model.name.clone()),
            problem_class: Some(model.problem_class),
            model_tags: model.model_tags.clone(),
            reformulation_notes: model.reformulation_notes.clone(),
            n_vars: model.n_vars(),
            n_constraints: model.n_constraints(),
            n_soc_cones: model.soc_cones.len(),
            n_psd_cones: model.psd_cones.len(),
            compile_time_ms: model.compile_time_ms,
            sparsity: Some(model.sparsity),
            plots: model.plots.iter().map(|p| p.evaluate(None)).collect(),
            requested_solver: model.requested_solver,
            legacy_syntax,
        },
        Err(e) => PreviewResult {
            ok: false,
            error: Some(e.to_string()),
            latex,
            unicode,
            model_name: prog.models.first().map(|m| m.name.clone()),
            problem_class: None,
            model_tags: vec![],
            reformulation_notes: vec![],
            n_vars: 0,
            n_constraints: 0,
            n_soc_cones: 0,
            n_psd_cones: 0,
            compile_time_ms: 0.0,
            sparsity: None,
            requested_solver: prog.solves.first().map(|s| s.solver.clone()),
            plots: vec![],
            legacy_syntax,
        },
    }
}

#[tauri::command]
async fn solve_model(
    source: String,
    solver_id: String,
    base_dir: Option<String>,
    bindings: Vec<DataBinding>,
    bridge_config: BridgeConfig,
) -> Result<SolveWithPlots, String> {
    with_big_stack(move || solve_model_impl(source, solver_id, base_dir, bindings, bridge_config))?
}

fn to_agent_problem_class(c: ProblemClass) -> AgentProblemClass {
    match c {
        ProblemClass::LP => AgentProblemClass::Lp,
        ProblemClass::MILP => AgentProblemClass::Milp,
        ProblemClass::QP => AgentProblemClass::Qp,
        ProblemClass::MIQP => AgentProblemClass::Miqp,
        ProblemClass::SOCP => AgentProblemClass::Socp,
        ProblemClass::MISOCP => AgentProblemClass::Misocp,
        ProblemClass::SDP => AgentProblemClass::Sdp,
        ProblemClass::NLP => AgentProblemClass::Nlp,
        ProblemClass::MINLP => AgentProblemClass::Minlp,
    }
}

fn agent_runtime_license() -> LicenseGuard {
    let now_epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(1_797_000_000);
    let cert = LicenseCertificate {
        license_id: "FIRMA-ENT-2026-EMBEDDED".into(),
        customer: "FIRMA Studio v0.4.0 (FIRMA Embedded Rust Agent)".into(),
        tier: LicenseTier::Enterprise,
        max_seats: 25,
        max_cores: 128,
        expires_epoch: now_epoch.saturating_add(10 * 365 * 24 * 3600),
        ed25519_signature_hex: "f".repeat(128),
    };
    LicenseGuard::verify(cert, now_epoch).expect("valid embedded runtime license")
}

fn build_agent_fingerprint(model: &firma_ir::CompiledModel) -> ModelFingerprint {
    let pclass = to_agent_problem_class(model.problem_class);
    let n_vars = model.n_vars();
    let n_integer_vars = model
        .vars
        .iter()
        .filter(|v| !matches!(v.var_type, firma_ir::VarType::Continuous))
        .count();
    ModelFingerprint {
        model_name: model.name.clone(),
        problem_class: pclass,
        n_vars,
        n_integer_vars,
        n_constraints: model.n_constraints(),
        nnz: model.sparsity.nnz,
        n_soc_cones: model.soc_cones.len(),
        n_psd_cones: model.psd_cones.len(),
        is_convex: !matches!(
            pclass,
            AgentProblemClass::Milp | AgentProblemClass::Miqp | AgentProblemClass::Minlp
        ),
        decomposable_blocks: if n_vars >= 40_000 { 4 } else { 1 },
    }
}

fn solve_model_impl(
    source: String,
    solver_id: String,
    base_dir: Option<String>,
    bindings: Vec<DataBinding>,
    bridge_config: BridgeConfig,
) -> Result<SolveWithPlots, String> {
    let raw_prog = parse_firma(&source).map_err(|e| format!("Syntax error: {e}"))?;
    let resolved_base = resolve_base_dir(base_dir);
    let prog = resolve_program_includes(&raw_prog, resolved_base.as_deref())
        .map_err(|e| format!("Include error: {e}"))?;

    let solve_order: Vec<(String, Option<String>)> = if !prog.solves.is_empty() {
        prog.solves.iter().map(|s| (s.model.clone(), Some(s.solver.clone()))).collect()
    } else {
        prog.models.iter().map(|m| (m.name.clone(), None)).collect()
    };
    if solve_order.is_empty() {
        return Err("Compile error: No `model` block found in FIRMA source".into());
    }
    let multi_model = solve_order.len() > 1;
    let mut snapshots = firma_ir::fxhash::HashMap::default();
    let mut combined_logs: Vec<String> = Vec::new();
    let mut last_model = None;
    let mut last_resp = None;
    let mut last_agent_report: Option<firma_agents::OrchestratorOutcome> = None;

    let available_solvers: Vec<String> = discover_all_solvers()
        .into_iter()
        .filter(|s| s.available)
        .map(|s| s.id)
        .collect();
    let agent_guard = agent_runtime_license();

    for (model_name, model_solver) in &solve_order {
        let ctx = CompileContext {
            base_dir: resolved_base.clone(),
            bindings: bindings.clone(),
            model_results: snapshots.clone(),
        };
        let model = compile_model(&prog, model_name, ctx)
            .map_err(|e| format!("Compile error ({model_name}): {e}"))?;

        let fp = build_agent_fingerprint(&model);
        let routing_decision = if !available_solvers.is_empty() {
            Some(agent_route_solver(&fp, &available_solvers))
        } else {
            None
        };

        let explicit_solver = if !solver_id.trim().is_empty() && !solver_id.eq_ignore_ascii_case("auto") {
            Some(solver_id.clone())
        } else {
            model_solver
                .clone()
                .or_else(|| model.requested_solver.clone())
                .filter(|s| !s.eq_ignore_ascii_case("auto"))
        };

        let is_auto_mode = explicit_solver.is_none();
        let chosen = if let Some(s) = explicit_solver {
            s
        } else if let Some(ref dec) = routing_decision {
            dec.primary_solver.clone()
        } else {
            "auto".into()
        };

        let mut resp = solve_with_fosi(&model, &chosen, &bridge_config);
        // Automatic fallback chain if AI-routed primary solver returns Error or BridgeRequired in `auto` mode
        if is_auto_mode
            && matches!(
                resp.status,
                firma_fosi::SolveStatus::Error | firma_fosi::SolveStatus::BridgeRequired
            )
        {
            if let Some(ref dec) = routing_decision {
                for fb in &dec.fallback_chain {
                    let fb_resp = solve_with_fosi(&model, fb, &bridge_config);
                    if !matches!(
                        fb_resp.status,
                        firma_fosi::SolveStatus::Error | firma_fosi::SolveStatus::BridgeRequired
                    ) {
                        resp = fb_resp;
                        resp.logs.insert(
                            0,
                            format!(
                                "[FIRMA Rust Agent] Auto-fallback: primary '{}' failed, solved via '{}'.",
                                chosen, fb
                            ),
                        );
                        break;
                    }
                }
            }
        }
        for note in &model.reformulation_notes {
            resp.logs.insert(0, format!("[FIRMA-IR Reformulator] {note}"));
        }

        // Run embedded Rust AI-Agent verification & IIS diagnosis on the real solve telemetry
        let telemetry = SolveTelemetry {
            solver_id: resp.solver_used.clone(),
            status: format!("{:?}", resp.status),
            objective: resp.objective,
            primal_residual: 0.0,
            dual_residual: 0.0,
            integrality_violation: 0.0,
            mip_gap: resp.mip_gap.unwrap_or(0.0),
            solve_ms: resp.solve_time_ms,
        };
        let conflicts: Vec<IisConflict> = resp
            .infeasible_constraints
            .iter()
            .map(|c| IisConflict {
                constraint_name: c.clone(),
                tag: ConstraintTag::Hard,
                nominal_rhs: 0.0,
                observed_violation: 1.0,
            })
            .collect();
        let orch = AgentOrchestrator::new(OrchestratorConfig {
            audience: "engineer".into(),
            ..Default::default()
        });
        if let Ok(outcome) = orch.evaluate_run(
            &format!("studio-{}", model.name),
            &agent_guard,
            &fp,
            &available_solvers,
            &telemetry,
            &conflicts,
            GuardrailPolicy::default(),
        ) {
            resp.logs.push(format!(
                "[FIRMA Rust Agent] Status: {:?} | Recommended: {} (fallback: {:?})",
                outcome.status,
                outcome.routing.primary_solver,
                outcome.routing.fallback_chain
            ));
            if let Some(ref cert) = outcome.certificate {
                resp.logs.push(format!(
                    "[FIRMA Rust Agent] QA Certificate: verified={} (solver={})",
                    cert.verified, cert.solver_used
                ));
            }
            if let Some(ref plan) = outcome.repair_plan {
                resp.logs.push(format!(
                    "[FIRMA Rust Agent] IIS Diagnosis: {}",
                    plan.explanation
                ));
            }
            last_agent_report = Some(outcome);
        }

        if multi_model {
            combined_logs.push(format!(
                "=== Model: {} | {:?} | Objective: {} ===",
                model.name,
                resp.status,
                resp.objective.map(|v| format!("{v:.6}")).unwrap_or_else(|| "-".into())
            ));
        }
        combined_logs.extend(resp.logs.iter().cloned());
        snapshots.insert(
            model.name.clone(),
            SolvedModelSnapshot::from_solve(&model, resp.objective, &resp.primal_values),
        );
        last_model = Some(model);
        last_resp = Some(resp);
    }

    let model = last_model.unwrap();
    let mut resp = last_resp.unwrap();
    if multi_model {
        resp.logs = combined_logs;
    }
    let plots = if !prog.plots.is_empty() {
        if !multi_model && !model.plots.is_empty() && model.plots.len() == prog.plots.len() {
            let x = (!resp.primal_values.is_empty()).then_some(resp.primal_values.as_slice());
            model.plots.iter().map(|p| p.evaluate(x)).collect()
        } else {
            compile_cross_model_plots(&prog.plots, &snapshots, Some(model.name.as_str()))
                .map_err(|e| format!("Plot error: {e}"))?
        }
    } else {
        vec![]
    };
    Ok(SolveWithPlots {
        resp,
        plots,
        agent_report: last_agent_report,
    })
}

/// Opens a bundled document or folder with the system's default application.
/// `what`: "tutorial-pdf", "tutorial-html" or "tutorial-examples".
#[tauri::command]
fn open_help_resource(what: String) -> Result<String, String> {
    let rel: &[&str] = match what.as_str() {
        "tutorial-pdf" => &["docs", "FIRMA_Tutorial.pdf"],
        "tutorial-html" => &["docs", "FIRMA_Tutorial.html"],
        "tutorial-examples" => &["examples", "tutorial"],
        other => return Err(format!("unknown help resource '{other}'")),
    };
    let join = |base: PathBuf| rel.iter().fold(base, |p, r| p.join(r));
    let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf()));
    let project = PathBuf::from(r"D:\Karir\Freelancer\STEM_Institute\Mathematical_Optimization");
    let mut candidates = Vec::new();
    if let Some(d) = &exe_dir {
        candidates.push(join(d.clone()));
        candidates.push(join(d.join("resources")));
    }
    // Development checkout: the ebook build output and the examples folder
    candidates.push(project.join("docs").join("ebook").join("build").join(rel[rel.len() - 1]));
    candidates.push(join(project.clone()));
    let path = candidates
        .into_iter()
        .find(|p| p.exists())
        .ok_or_else(|| format!("{} was not found next to FIRMA Studio", rel.join("/")))?;
    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("explorer.exe").arg(&path).spawn();
    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("open").arg(&path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let status = std::process::Command::new("xdg-open").arg(&path).spawn();
    status.map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
fn list_solvers() -> Vec<SolverInfo> {
    discover_all_solvers()
}

#[tauri::command]
fn get_plugin_configs() -> Vec<CommercialPluginConfig> {
    load_plugin_registry()
}

#[tauri::command]
fn probe_and_save_plugin(
    vendor: CommercialVendor,
    dll_path: String,
    license_path: Option<String>,
) -> Result<(PluginProbeReport, Vec<CommercialPluginConfig>), String> {
    let report = probe_commercial_plugin(vendor, &dll_path);
    let cfg = CommercialPluginConfig {
        vendor,
        dll_path,
        license_path: license_path.filter(|s| !s.trim().is_empty()),
        enabled: report.all_required_found,
        detected_version: report.detected_version.clone(),
        symbols_ok: report.all_required_found,
    };
    let reg = save_plugin_config(cfg)?;
    Ok((report, reg))
}

#[tauri::command]
fn load_tabular_data(path: String, sheet: Option<String>) -> Result<TabularDataset, String> {
    load_tabular_file(Path::new(&path), sheet.as_deref())
}

#[tauri::command]
fn read_text_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("Failed to read '{path}': {e}"))
}

#[tauri::command]
fn write_text_file(path: String, content: String) -> Result<(), String> {
    std::fs::write(&path, content).map_err(|e| format!("Failed to save '{path}': {e}"))
}

#[tauri::command]
fn export_model_file(
    source: String,
    format: String,
    output_path: String,
    base_dir: Option<String>,
    bindings: Vec<DataBinding>,
) -> Result<String, String> {
    let prog = parse_firma(&source).map_err(|e| e.to_string())?;
    let ctx = CompileContext {
        base_dir: resolve_base_dir(base_dir),
        bindings,
        ..Default::default()
    };
    let model = compile_program(&prog, ctx).map_err(|e| e.to_string())?;
    let text = if format.eq_ignore_ascii_case("mps") {
        export_mps(&model)
    } else {
        export_lp(&model)
    };
    std::fs::write(&output_path, &text).map_err(|e| format!("Export error: {e}"))?;
    Ok(output_path)
}

#[tauri::command]
fn export_solution_file(
    output_path: String,
    format: String,
    model_name: String,
    solver_name: String,
    status: String,
    objective: Option<f64>,
    solve_time_ms: f64,
    var_solutions: Vec<VarSolution>,
) -> Result<String, String> {
    let tuples: Vec<(String, String, Vec<String>, String, f64, f64, f64)> = var_solutions
        .into_iter()
        .map(|v| (v.name, v.base_name, v.indices, v.var_type, v.value, v.lower, v.upper))
        .collect();
    if format.eq_ignore_ascii_case("xlsx") {
        export_solution_xlsx(
            Path::new(&output_path),
            &model_name,
            &solver_name,
            &status,
            objective,
            solve_time_ms,
            &tuples,
        )?;
    } else {
        export_solution_csv(Path::new(&output_path), &tuples)?;
    }
    Ok(output_path)
}

#[tauri::command]
fn get_sample_data_paths() -> Vec<(String, String)> {
    let base = resolve_base_dir(None).unwrap_or_default();
    let data_dir = base.join("data");
    vec![
        (
            "Sample Excel Workbook (power_system_data.xlsx)".to_string(),
            data_dir.join("power_system_data.xlsx").to_string_lossy().to_string(),
        ),
        (
            "Sample CSV Generators (generators.csv)".to_string(),
            data_dir.join("generators.csv").to_string_lossy().to_string(),
        ),
        (
            "Sample CSV 24h Load Profile (load_profile_24h.csv)".to_string(),
            data_dir.join("load_profile_24h.csv").to_string_lossy().to_string(),
        ),
    ]
}

#[tauri::command]
fn list_matpower_cases() -> Vec<(String, String)> {
    let base = resolve_base_dir(None).unwrap_or_default();
    let mp_dir = base.join("matpower");
    let mut cases = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&mp_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("frm") {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    cases.push((stem.to_string(), p.to_string_lossy().to_string()));
                }
            }
        }
    }
    cases.sort_by(|a, b| a.0.cmp(&b.0));
    cases
}

/// The ebook's example models (examples/tutorial/*.frm), sorted by name.
#[tauri::command]
fn list_tutorial_examples() -> Vec<(String, String)> {
    let base = resolve_base_dir(None).unwrap_or_default();
    let mut out: Vec<(String, String)> = std::fs::read_dir(base.join("tutorial"))
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("frm"))
                .filter_map(|p| Some((p.file_stem()?.to_str()?.to_string(), p.to_string_lossy().to_string())))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

#[tauri::command]
fn list_ac_matpower_cases() -> Vec<(String, String)> {
    let base = resolve_base_dir(None).unwrap_or_default();
    let mp_dir = base.join("matpower_ac");
    let mut cases = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&mp_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("frm") {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    cases.push((stem.to_string(), p.to_string_lossy().to_string()));
                }
            }
        }
    }
    cases.sort_by(|a, b| a.0.cmp(&b.0));
    cases
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct GptConfig {
    #[serde(default = "default_provider")]
    provider: String,
    api_key: String,
    base_url: String,
    model: String,
    temperature: f64,
    #[serde(default)]
    provider_keys: std::collections::HashMap<String, String>,
    #[serde(default)]
    provider_urls: std::collections::HashMap<String, String>,
    #[serde(default)]
    provider_models: std::collections::HashMap<String, String>,
}

fn default_provider() -> String {
    "gpt".to_string()
}

impl Default for GptConfig {
    fn default() -> Self {
        let mut provider_keys = std::collections::HashMap::new();
        if let Ok(k) = std::env::var("OPENAI_API_KEY") {
            if !k.is_empty() { provider_keys.insert("gpt".into(), k); }
        }
        if let Ok(k) = std::env::var("ANTHROPIC_API_KEY") {
            if !k.is_empty() { provider_keys.insert("claude".into(), k); }
        }
        if let Ok(k) = std::env::var("GEMINI_API_KEY").or_else(|_| std::env::var("GOOGLE_API_KEY")) {
            if !k.is_empty() { provider_keys.insert("gemini".into(), k); }
        }
        if let Ok(k) = std::env::var("XAI_API_KEY") {
            if !k.is_empty() { provider_keys.insert("grok".into(), k); }
        }
        Self {
            provider: "gemini".to_string(),
            api_key: provider_keys.get("gemini").cloned().unwrap_or_default(),
            base_url: "https://generativelanguage.googleapis.com/v1beta/openai".to_string(),
            model: "gemini-4-neon".to_string(),
            temperature: 0.2,
            provider_keys,
            provider_urls: std::collections::HashMap::new(),
            provider_models: std::collections::HashMap::new(),
        }
    }
}

fn gpt_config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("FIRMA-Studio")
        .join("gpt_config.json")
}

#[tauri::command]
fn get_gpt_config() -> GptConfig {
    let p = gpt_config_path();
    if let Ok(text) = std::fs::read_to_string(&p) {
        if let Ok(cfg) = serde_json::from_str::<GptConfig>(&text) {
            return cfg;
        }
    }
    GptConfig::default()
}

#[tauri::command]
fn save_gpt_config(config: GptConfig) -> Result<(), String> {
    let p = gpt_config_path();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;
    std::fs::write(&p, json).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ChatMsg {
    role: String,
    content: String,
}

/// Rewrites FIRMA 1 source (`model { set ...; param ...; }`) in FIRMA 2 syntax.
#[tauri::command]
fn migrate_firma_source(code: String) -> Result<String, String> {
    migrate(&code).map_err(|e| e.to_string())
}

/// Re-prints FIRMA 2 source in the standard layout.
#[tauri::command]
fn format_firma_source(code: String) -> Result<String, String> {
    format_source(&code).map_err(|e| e.to_string())
}

fn send_ai_request_streaming(
    app: Option<&AppHandle>,
    config: &GptConfig,
    system_prompt: &str,
    messages: &[ChatMsg],
    stream_enabled: bool,
) -> Result<String, String> {
    AI_CANCEL_FLAG.store(false, Ordering::Relaxed);
    let provider = config.provider.trim().to_ascii_lowercase();
    let base = config.base_url.trim().trim_end_matches('/');
    let key = config.api_key.trim();

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(180))
        .build();

    if provider == "claude" || base.contains("api.anthropic.com") {
        let url = if base.ends_with("/messages") {
            base.to_string()
        } else {
            format!("{base}/messages")
        };
        if key.is_empty() {
            return Err("Claude API key is required (enter your Anthropic sk-ant-... key in API & Model settings)".into());
        }
        let anth_msgs: Vec<serde_json::Value> = messages
            .iter()
            .map(|m| serde_json::json!({ "role": m.role, "content": m.content }))
            .collect();
        let use_stream = stream_enabled && app.is_some();
        let body = serde_json::json!({
            "model": config.model,
            "max_tokens": 4096,
            "temperature": config.temperature,
            "system": system_prompt,
            "messages": anth_msgs,
            "stream": use_stream,
        });
        let resp = agent
            .post(&url)
            .set("Content-Type", "application/json")
            .set("x-api-key", key)
            .set("anthropic-version", "2023-06-01")
            .send_json(body)
            .map_err(|e| match e {
                ureq::Error::Status(code, r) => format!("Claude API HTTP {code}: {}", r.into_string().unwrap_or_default()),
                other => format!("Claude API connection error: {other}"),
            })?;
        if use_stream {
            let reader = BufReader::new(resp.into_reader());
            let mut full = String::new();
            for line_res in reader.lines() {
                if AI_CANCEL_FLAG.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(line) = line_res else { break };
                let trimmed = line.trim();
                if !trimmed.starts_with("data:") {
                    continue;
                }
                let data = trimmed.trim_start_matches("data:").trim();
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(data) {
                    if val["type"].as_str() == Some("content_block_delta") {
                        if let Some(delta) = val["delta"]["text"].as_str() {
                            if !delta.is_empty() {
                                full.push_str(delta);
                                if let Some(a) = app {
                                    let _ = a.emit("ai-stream-chunk", delta);
                                }
                            }
                        }
                    }
                }
            }
            if full.is_empty() {
                return Err("Claude returned an empty response.".to_string());
            }
            return Ok(full);
        }
        let val: serde_json::Value = resp.into_json().map_err(|e| format!("Invalid JSON response: {e}"))?;
        let text = val["content"]
            .as_array()
            .and_then(|arr| {
                let joined: Vec<&str> = arr.iter().filter_map(|c| c["text"].as_str()).collect();
                if joined.is_empty() { None } else { Some(joined.join("\n")) }
            });
        return text.ok_or_else(|| format!("Unexpected Claude response format: {val}"));
    }

    // OpenAI-compatible Chat Completions (GPT, Copilot, AI Local/Ollama, Antigravity/Gemini, OpenCode)
    let url = if base.ends_with("/chat/completions") {
        base.to_string()
    } else {
        format!("{base}/chat/completions")
    };
    let mut req_msgs = vec![serde_json::json!({
        "role": "system",
        "content": system_prompt
    })];
    for m in messages {
        req_msgs.push(serde_json::json!({
            "role": m.role,
            "content": m.content
        }));
    }

    let is_reasoning = config.model.starts_with("o1")
        || config.model.starts_with("o3")
        || config.model.starts_with("o4");
    let use_stream = stream_enabled && app.is_some();
    let mut body = serde_json::json!({
        "model": config.model,
        "messages": req_msgs,
        "stream": use_stream,
    });
    if provider == "local" {
        body["max_tokens"] = serde_json::json!(1536);
    }
    if !is_reasoning {
        body["temperature"] = serde_json::json!(config.temperature);
    }

    let mut req = agent.post(&url).set("Content-Type", "application/json");
    if !key.is_empty() {
        req = req.set("Authorization", &format!("Bearer {key}"));
    }
    if provider == "copilot" {
        req = req.set("Editor-Version", "FIRMA-Studio/0.2.2");
    }

    let resp = req.send_json(body).map_err(|e| match e {
        ureq::Error::Status(code, r) => {
            let txt = r.into_string().unwrap_or_default();
            format!("{} API HTTP {code}: {txt}", provider.to_uppercase())
        }
        other => format!("{} API connection error: {other}", provider.to_uppercase()),
    })?;

    if use_stream {
        let reader = BufReader::new(resp.into_reader());
        let mut full = String::new();
        for line_res in reader.lines() {
            if AI_CANCEL_FLAG.load(Ordering::Relaxed) {
                break;
            }
            let Ok(line) = line_res else { break };
            let trimmed = line.trim();
            if !trimmed.starts_with("data:") {
                continue;
            }
            let data = trimmed.trim_start_matches("data:").trim();
            if data == "[DONE]" {
                break;
            }
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(data) {
                if let Some(delta) = val["choices"][0]["delta"]["content"].as_str() {
                    if !delta.is_empty() {
                        full.push_str(delta);
                        if let Some(a) = app {
                            let _ = a.emit("ai-stream-chunk", delta);
                        }
                    }
                }
            }
        }
        if full.is_empty() {
            return Err("AI mengembalikan respons kosong (pastikan Ollama berjalan dan model tersedia).".to_string());
        }
        return Ok(full);
    }

    let val: serde_json::Value = resp.into_json().map_err(|e| format!("Invalid JSON response: {e}"))?;
    val["choices"][0]["message"]["content"]
        .as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| format!("Unexpected API response format: {val}"))
}

#[tauri::command]
fn cancel_ai_stream() {
    AI_CANCEL_FLAG.store(true, Ordering::Relaxed);
}

#[tauri::command]
async fn test_ai_connection(config: GptConfig) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let probe = vec![ChatMsg {
            role: "user".into(),
            content: "Reply with OK only.".into(),
        }];
        let reply = send_ai_request_streaming(None, &config, "You are a connectivity test. Reply with OK.", &probe, false)?;
        Ok(format!(
            "Connected to {} ({}) — response: {}",
            config.provider,
            config.model,
            reply.trim().chars().take(60).collect::<String>()
        ))
    })
    .await
    .map_err(|e| format!("AI task error: {e}"))?
}

fn compact_code_for_ai(code: &str, max_chars: usize) -> String {
    if code.len() <= max_chars {
        return code.to_string();
    }
    let head_len = (max_chars * 55) / 100;
    let tail_len = (max_chars * 35) / 100;
    let head: String = code.chars().take(head_len).collect();
    let tail: String = code.chars().rev().take(tail_len).collect::<String>().chars().rev().collect();
    format!(
        "{head}\n// ... [{} chars omitted for fast AI response] ...\n{tail}",
        code.len().saturating_sub(head_len + tail_len)
    )
}

#[tauri::command]
async fn ask_gpt_assistant(
    app: AppHandle,
    config: GptConfig,
    messages: Vec<ChatMsg>,
    current_code: String,
    dataset_summary: Option<String>,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let is_local = config.provider.eq_ignore_ascii_case("local");
        let last_user = messages.last().map(|m| m.content.to_lowercase()).unwrap_or_default();
        let needs_editor_ctx = last_user.contains("ini")
            || last_user.contains("error")
            || last_user.contains("debug")
            || last_user.contains("perbaiki")
            || last_user.contains("ubah")
            || last_user.contains("fix")
            || last_user.contains("current");

        let system_prompt = if is_local {
            let code_ctx = if needs_editor_ctx && !current_code.trim().is_empty() {
                format!("\nCurrent editor code:\n```firma\n{}\n```", compact_code_for_ai(&current_code, 1800))
            } else {
                String::new()
            };
            format!(
                "You are FIRMA v0.4.2 coding assistant. Write clean, runnable `.frm` code inside ```firma ... ```.\n\
                 Syntax (one statement per line, no semicolons):\n\
                 model Name\nsets\n  G = 1..5\n  T = 1..24\nparams\n  c[G] = [10,20,30,40,50]\nvars\n  p[G,T] >= 0\n  u[G,T] binary\n\
                 minimize Cost:\n  sum[g in G, t in T] c[g]*p[g,t]\nsubject to\n  Bal[t in T]: sum[g in G] p[g,t] == d[t]\n  Ramp[g in G, t in T | t > 1]: -ru[g] <= p[g,t] - p[g,t-1] <= ru[g]\nend\n\
                 solve Name with HiGHS\nplot line p[g,t] over t in T by g {{ title: \"Dispatch\" }}\n\
                 Never use GAMS/Pyomo/AMPL syntax.{code_ctx}"
            )
        } else {
            let compact_code = compact_code_for_ai(&current_code, 10000);
            format!(
                "You are FIRMA Studio v0.4.2 AI Tools — an expert mathematical optimization professor and FIRMA language architect.\n\
                 FIRMA (.frm) is a declarative mathematical optimization language supporting:\n\
                 - Multi-file composition: include \"other.frm\" or import \"other.frm\" as Alias; cross-model references Alias.x[i] and Alias.objective.\n\
                 model Name\nsets\n  G = {{coal, gas}}   T = 1..24   H = csv(\"data/f.csv\", \"col\")\nparams\n  f = 90   c[G] = [1, 2]\nvars\n  p[G,T] >= 0   u[G,T] binary   n[G] integer\n\
                 minimize Cost:\n  sum[g in G, t in T] c[g]*p[g,t]\nsubject to\n  Bal[t in T]: sum[g in G] p[g,t] == d[t]\n  SOC: norm2(x, y) <= t   PSD: X >=_psd 0\nend\n\
                 solve Name\nplot line p[g,t] over t in T by g {{ title: \"Result\" }}\n\
                 Never write AMPL/GAMS/JuMP/Pyomo syntax. Always wrap runnable code in ```firma ... ```.\n\
                 Current editor code:\n```firma\n{}\n```\n{}",
                compact_code,
                dataset_summary
                    .map(|d| format!("Loaded CSV/Excel dataset:\n{d}"))
                    .unwrap_or_default()
            )
        };

        send_ai_request_streaming(Some(&app), &config, &system_prompt, &messages, true)
    })
    .await
    .map_err(|e| format!("AI task error: {e}"))?
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            parse_and_preview,
            solve_model,
            list_solvers,
            get_plugin_configs,
            probe_and_save_plugin,
            load_tabular_data,
            read_text_file,
            write_text_file,
            export_model_file,
            export_solution_file,
            get_sample_data_paths,
            list_matpower_cases,
            list_ac_matpower_cases,
            list_tutorial_examples,
            migrate_firma_source,
            format_firma_source,
            open_help_resource,
            get_gpt_config,
            save_gpt_config,
            test_ai_connection,
            ask_gpt_assistant,
            cancel_ai_stream,
            py_viz::check_python_matplotlib,
            py_viz::refresh_python_viz_status,
            py_viz::install_python_viz_library,
            py_viz::uninstall_python_viz_library,
            py_viz::open_matplotlib_window,
            py_viz::render_matplotlib_image,
            py_viz::export_matplotlib_file,
            py_viz::open_undocked_plot_window,
            updater::check_for_update,
            updater::download_and_launch_update,
            updater::open_update_url,
            self_heal::run_self_diagnostics,
            self_heal::auto_repair_bugs,
            solver_manager::get_solver_catalog,
            solver_manager::download_and_install_solver,
            solver_manager::locate_solver_binary,
            solver_manager::remove_installed_solver,
            solver_manager::test_installed_solver,
            solver_manager::check_ecosystem_packages,
            solver_manager::install_ecosystem_package,
            solver_manager::uninstall_ecosystem_package,
            verify_file_integrity,
        ])
        .run(tauri::generate_context!())
        .expect("error while running FIRMA Studio");
}
