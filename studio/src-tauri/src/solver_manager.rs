//! External Solver Download & Management (Legal-Compliant On-Demand Installer)
//!
//! External open-source (MIT, Apache-2.0, EPL-2.0, GPL-3.0, LGPL-2.1) and commercial solvers
//! are NOT bundled inside the FIRMA installer. Instead, users can:
//! - One-click Download & Install open-source solvers into `%LOCALAPPDATA%\FIRMA\solvers\<id>`
//! - Locate an already-installed binary/DLL anywhere on disk
//! - Test any installed solver against a built-in verification LP
//! - Remove a FIRMA-managed solver installation
//! - Open official vendor download pages for commercial solvers

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use firma_fosi::solver_store;
use firma_fosi::{discover_all_solvers, solve_with_fosi, BridgeConfig, SolveStatus};
use firma_ir::{compile_program, CompileContext};
use firma_syntax::parse_firma;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolverCatalogEntry {
    pub id: String,
    pub name: String,
    pub category: String, // "open_source" | "commercial"
    pub license: String,
    pub capabilities: String,
    pub usage_example: String,
    pub note: String,
    pub website_url: String,
    pub download_url: String,
    pub can_auto_download: bool,
    pub installed: bool,
    pub installed_path: Option<String>,
    pub can_remove: bool,
    pub binary_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolverActionResult {
    pub ok: bool,
    pub solver_id: String,
    pub message: String,
    pub installed_path: Option<String>,
    pub elapsed_ms: Option<f64>,
}

struct SolverSpec {
    id: &'static str,
    name: &'static str,
    category: &'static str,
    license: &'static str,
    capabilities: &'static str,
    usage_example: &'static str,
    note: &'static str,
    website_url: &'static str,
    download_url: &'static str,
    /// GitHub `owner/repo` to query `/releases/latest` for Windows x64 archives, if available.
    github_repo: Option<&'static str>,
    /// Keywords that must appear in the GitHub release asset filename (lowercase).
    asset_keywords: &'static [&'static str],
    /// Direct archive URL fallback (if not using GitHub Releases API).
    direct_archive_url: Option<&'static str>,
    /// Candidate executable or shared library filenames to locate after extraction.
    target_files: &'static [&'static str],
    binary_hint: &'static str,
}

const SOLVER_SPECS: &[SolverSpec] = &[
    // ==================== Open-Source Solvers ====================
    SolverSpec {
        id: "HiGHS",
        name: "HiGHS",
        category: "open_source",
        license: "MIT",
        capabilities: "LP, MILP, QP",
        usage_example: "solve M with HiGHS",
        note: "QP supports continuous variables only. Called in-process via C-API (libhighs.dll).",
        website_url: "https://highs.dev/",
        download_url: "https://github.com/JuliaBinaryWrappers/HiGHS_jll.jl/releases",
        github_repo: Some("JuliaBinaryWrappers/HiGHS_jll.jl"),
        asset_keywords: &["x86_64-w64-mingw32", ".tar.gz"],
        direct_archive_url: None,
        target_files: &["libhighs.dll", "highs.dll", "highs.exe"],
        binary_hint: "libhighs.dll",
    },
    SolverSpec {
        id: "SCIP",
        name: "SCIP",
        category: "open_source",
        license: "Apache-2.0 (v8.0.3+)",
        capabilities: "LP, MILP, QP, SOCP/QCP, NLP, global MINLP",
        usage_example: "solve M with SCIP",
        note: "Global solver for MINLP. Older versions used an academic license; v8.0.3+ is licensed under Apache-2.0.",
        website_url: "https://www.scipopt.org/",
        download_url: "https://www.scipopt.org/index.php#download",
        github_repo: Some("scipopt/scip"),
        asset_keywords: &["win", "x64", ".zip"],
        direct_archive_url: None,
        target_files: &["scip.exe", "scip"],
        binary_hint: "scip.exe",
    },
    SolverSpec {
        id: "CBC",
        name: "CBC",
        category: "open_source",
        license: "EPL-2.0",
        capabilities: "LP, MILP",
        usage_example: "solve M with CBC",
        note: "COIN-OR Branch-and-Cut MILP solver.",
        website_url: "https://github.com/coin-or/Cbc",
        download_url: "https://github.com/coin-or/Cbc/releases",
        github_repo: Some("coin-or/Cbc"),
        asset_keywords: &["w64", ".zip"],
        direct_archive_url: None,
        target_files: &["cbc.exe", "cbc"],
        binary_hint: "cbc.exe",
    },
    SolverSpec {
        id: "Clp",
        name: "Clp",
        category: "open_source",
        license: "EPL-2.0",
        capabilities: "LP",
        usage_example: "solve M with Clp",
        note: "COIN-OR Linear Programming simplex & barrier solver.",
        website_url: "https://github.com/coin-or/Clp",
        download_url: "https://github.com/coin-or/Clp/releases",
        github_repo: Some("coin-or/Clp"),
        asset_keywords: &["w64", ".zip"],
        direct_archive_url: None,
        target_files: &["clp.exe", "clp"],
        binary_hint: "clp.exe",
    },
    SolverSpec {
        id: "SYMPHONY",
        name: "SYMPHONY",
        category: "open_source",
        license: "EPL-2.0",
        capabilities: "LP, MILP",
        usage_example: "solve M with SYMPHONY",
        note: "COIN-OR parallel open-source MILP solver.",
        website_url: "https://github.com/coin-or/SYMPHONY",
        download_url: "https://github.com/coin-or/SYMPHONY/releases",
        github_repo: Some("coin-or/SYMPHONY"),
        asset_keywords: &["w64", ".zip"],
        direct_archive_url: None,
        target_files: &["symphony.exe", "symphony"],
        binary_hint: "symphony.exe",
    },
    SolverSpec {
        id: "GLPK",
        name: "GLPK",
        category: "open_source",
        license: "GPL-3.0",
        capabilities: "LP, MILP",
        usage_example: "solve M with GLPK",
        note: "GPL-3.0: not bundled in the FIRMA installer — downloaded separately by the user.",
        website_url: "https://www.gnu.org/software/glpk/",
        download_url: "https://sourceforge.net/projects/winglpk/files/latest/download",
        github_repo: None,
        asset_keywords: &[],
        direct_archive_url: Some("https://sourceforge.net/projects/winglpk/files/winglpk/GLPK-4.65/winglpk-4.65.zip/download"),
        target_files: &["glpsol.exe", "glpsol"],
        binary_hint: "glpsol.exe",
    },
    SolverSpec {
        id: "LPSOLVE",
        name: "lp_solve",
        category: "open_source",
        license: "LGPL-2.1",
        capabilities: "LP, MILP",
        usage_example: "solve M with LPSOLVE",
        note: "LGPL-2.1: downloaded separately to keep FIRMA licensing clean.",
        website_url: "https://lpsolve.sourceforge.net/",
        download_url: "https://github.com/lp-solve/lp_solve/releases",
        github_repo: Some("lp-solve/lp_solve"),
        asset_keywords: &["win64", ".zip"],
        direct_archive_url: None,
        target_files: &["lp_solve.exe", "lpsolve.exe", "lp_solve"],
        binary_hint: "lp_solve.exe",
    },
    SolverSpec {
        id: "Ipopt",
        name: "Ipopt",
        category: "open_source",
        license: "EPL-2.0",
        capabilities: "LP, QP, SOCP/QCP, NLP",
        usage_example: "solve M with Ipopt",
        note: "Local optimum for nonconvex problems. Called in-process via C-API (libipopt-3.dll).",
        website_url: "https://coin-or.github.io/Ipopt/",
        download_url: "https://github.com/coin-or/Ipopt/releases",
        github_repo: Some("coin-or/Ipopt"),
        asset_keywords: &["win64", ".zip"],
        direct_archive_url: None,
        target_files: &["libipopt-3.dll", "ipopt-3.dll", "ipopt.dll", "ipopt.exe"],
        binary_hint: "libipopt-3.dll",
    },
    SolverSpec {
        id: "Bonmin",
        name: "Bonmin",
        category: "open_source",
        license: "EPL-2.0",
        capabilities: "MILP, convex MINLP",
        usage_example: "solve M with Bonmin",
        note: "COIN-OR Basic Open-source Nonlinear Mixed INteger programming solver.",
        website_url: "https://github.com/coin-or/Bonmin",
        download_url: "https://github.com/coin-or/Bonmin/releases",
        github_repo: Some("coin-or/Bonmin"),
        asset_keywords: &["w64", ".zip"],
        direct_archive_url: None,
        target_files: &["bonmin.exe", "bonmin"],
        binary_hint: "bonmin.exe",
    },
    SolverSpec {
        id: "Couenne",
        name: "Couenne",
        category: "open_source",
        license: "EPL-2.0",
        capabilities: "NLP, global MINLP",
        usage_example: "solve M with Couenne",
        note: "COIN-OR global deterministic spatial branch-and-bound solver for nonconvex MINLP.",
        website_url: "https://github.com/coin-or/Couenne",
        download_url: "https://github.com/coin-or/Couenne/releases",
        github_repo: Some("coin-or/Couenne"),
        asset_keywords: &["w64", ".zip"],
        direct_archive_url: None,
        target_files: &["couenne.exe", "couenne"],
        binary_hint: "couenne.exe",
    },
    SolverSpec {
        id: "OSQP",
        name: "OSQP",
        category: "open_source",
        license: "Apache-2.0",
        capabilities: "LP, QP",
        usage_example: "solve M with OSQP",
        note: "ADMM-based Operator Splitting Quadratic Program solver.",
        website_url: "https://osqp.org/",
        download_url: "https://github.com/osqp/osqp/releases",
        github_repo: Some("osqp/osqp"),
        asset_keywords: &["windows", ".zip"],
        direct_archive_url: None,
        target_files: &["osqp.exe", "osqp.dll"],
        binary_hint: "osqp.exe",
    },
    SolverSpec {
        id: "SCS",
        name: "SCS",
        category: "open_source",
        license: "MIT",
        capabilities: "LP, QP, SOCP, SDP",
        usage_example: "solve M with SCS",
        note: "Splitting Conic Solver for large-scale conic optimization.",
        website_url: "https://www.cvxgrp.org/scs/",
        download_url: "https://github.com/cvxgrp/scs/releases",
        github_repo: None,
        asset_keywords: &[],
        direct_archive_url: None,
        target_files: &["scs.exe", "scs"],
        binary_hint: "scs.exe",
    },
    // ==================== Commercial Solvers (Official Link Only) ====================
    SolverSpec {
        id: "Gurobi",
        name: "Gurobi Optimizer",
        category: "commercial",
        license: "Commercial / Free Academic",
        capabilities: "LP, MILP, QP, MIQP, SOCP, MISOCP, MINLP",
        usage_example: "solve M with Gurobi",
        note: "Download from the official Gurobi website, then link gurobi*.dll via Locate / Plugin.",
        website_url: "https://www.gurobi.com/downloads/",
        download_url: "https://www.gurobi.com/downloads/gurobi-software/",
        github_repo: None,
        asset_keywords: &[],
        direct_archive_url: None,
        target_files: &["gurobi120.dll", "gurobi110.dll", "gurobi100.dll"],
        binary_hint: "gurobi120.dll",
    },
    SolverSpec {
        id: "CPLEX",
        name: "IBM ILOG CPLEX",
        category: "commercial",
        license: "Commercial / Free Academic",
        capabilities: "LP, MILP, QP, MIQP, SOCP, MISOCP",
        usage_example: "solve M with CPLEX",
        note: "Download from IBM Academic Initiative / Passport Advantage, then link cplex*.dll.",
        website_url: "https://www.ibm.com/products/ilog-cplex-optimization-studio",
        download_url: "https://www.ibm.com/products/ilog-cplex-optimization-studio",
        github_repo: None,
        asset_keywords: &[],
        direct_archive_url: None,
        target_files: &["cplex2211.dll", "cplex2210.dll"],
        binary_hint: "cplex2211.dll",
    },
    SolverSpec {
        id: "Xpress",
        name: "FICO Xpress",
        category: "commercial",
        license: "Commercial / Community",
        capabilities: "LP, MILP, QP, SOCP, NLP, MINLP",
        usage_example: "solve M with Xpress",
        note: "Download FICO Xpress from the official FICO website, then link xprs.dll.",
        website_url: "https://www.fico.com/en/products/fico-xpress-optimization",
        download_url: "https://www.fico.com/en/products/fico-xpress-optimization",
        github_repo: None,
        asset_keywords: &[],
        direct_archive_url: None,
        target_files: &["xprs.dll"],
        binary_hint: "xprs.dll",
    },
    SolverSpec {
        id: "COPT",
        name: "Cardinal Optimizer (COPT)",
        category: "commercial",
        license: "Commercial / Free Academic",
        capabilities: "LP, MILP, QP, SOCP, SDP",
        usage_example: "solve M with COPT",
        note: "Download from Cardinal Operations (shanshu.ai), then link copt.dll.",
        website_url: "https://www.shanshu.ai/copt",
        download_url: "https://www.shanshu.ai/copt",
        github_repo: None,
        asset_keywords: &[],
        direct_archive_url: None,
        target_files: &["copt.dll"],
        binary_hint: "copt.dll",
    },
    SolverSpec {
        id: "MOSEK",
        name: "MOSEK Conic",
        category: "commercial",
        license: "Commercial / Free Academic",
        capabilities: "LP, MILP, QP, SOCP, SDP",
        usage_example: "solve M with MOSEK",
        note: "Download from mosek.com/downloads, then link mosek64_*.dll.",
        website_url: "https://www.mosek.com/downloads/",
        download_url: "https://www.mosek.com/downloads/",
        github_repo: None,
        asset_keywords: &[],
        direct_archive_url: None,
        target_files: &["mosek64_10_2.dll", "mosek64_10_1.dll"],
        binary_hint: "mosek64_10_2.dll",
    },
    SolverSpec {
        id: "KNITRO",
        name: "Artelys KNITRO",
        category: "commercial",
        license: "Commercial / Academic",
        capabilities: "LP, QP, NLP, MINLP",
        usage_example: "solve M with KNITRO",
        note: "Download from artelys.com, then link knitro*.dll.",
        website_url: "https://www.artelys.com/solvers/knitro/",
        download_url: "https://www.artelys.com/solvers/knitro/",
        github_repo: None,
        asset_keywords: &[],
        direct_archive_url: None,
        target_files: &["knitro1400.dll"],
        binary_hint: "knitro1400.dll",
    },
];

fn find_spec(solver_id: &str) -> Option<&'static SolverSpec> {
    let lower = solver_id.to_ascii_lowercase();
    SOLVER_SPECS
        .iter()
        .find(|s| s.id.to_ascii_lowercase() == lower || s.name.to_ascii_lowercase() == lower)
}

#[tauri::command]
pub fn get_solver_catalog() -> Vec<SolverCatalogEntry> {
    let discovered = discover_all_solvers();
    let saved_map = solver_store::load_solver_paths();

    SOLVER_SPECS
        .iter()
        .map(|spec| {
            let id_lower = spec.id.to_ascii_lowercase();
            let disc = discovered
                .iter()
                .find(|d| d.id.to_ascii_lowercase() == id_lower);
            let installed = disc.map(|d| d.available).unwrap_or(false);
            let installed_path = disc.and_then(|d| d.dll_path.clone()).or_else(|| {
                saved_map
                    .get(&id_lower)
                    .filter(|p| Path::new(p).is_file())
                    .cloned()
            });
            let install_dir = solver_store::solver_install_dir(spec.id);
            let can_remove =
                saved_map.contains_key(&id_lower) || install_dir.exists();
            let can_auto_download = spec.category == "open_source"
                && (spec.github_repo.is_some() || spec.direct_archive_url.is_some());

            SolverCatalogEntry {
                id: spec.id.to_string(),
                name: spec.name.to_string(),
                category: spec.category.to_string(),
                license: spec.license.to_string(),
                capabilities: spec.capabilities.to_string(),
                usage_example: spec.usage_example.to_string(),
                note: spec.note.to_string(),
                website_url: spec.website_url.to_string(),
                download_url: spec.download_url.to_string(),
                can_auto_download,
                installed,
                installed_path,
                can_remove,
                binary_hint: spec.binary_hint.to_string(),
            }
        })
        .collect()
}

fn build_http_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(12))
        .timeout_read(Duration::from_secs(120))
        .user_agent("FIRMA-Studio/0.4.2")
        .build()
}

fn resolve_github_asset(
    agent: &ureq::Agent,
    repo: &str,
    keywords: &[&str],
) -> Result<(String, String), String> {
    let api_url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let resp = agent
        .get(&api_url)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Failed to query GitHub releases for {repo}: {e}"))?;
    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| format!("Invalid GitHub JSON response: {e}"))?;
    let assets = json
        .get("assets")
        .and_then(|v| v.as_array())
        .ok_or_else(|| format!("No release assets found in {repo}"))?;

    for asset in assets {
        let Some(name) = asset.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(url) = asset.get("browser_download_url").and_then(|v| v.as_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if keywords.iter().all(|kw| lower.contains(&kw.to_ascii_lowercase())) {
            return Ok((name.to_string(), url.to_string()));
        }
    }

    // Relaxed fallback: any windows zip or tar.gz asset
    for asset in assets {
        let Some(name) = asset.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(url) = asset.get("browser_download_url").and_then(|v| v.as_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if (lower.contains("win64") || lower.contains("w64") || lower.contains("windows"))
            && (lower.ends_with(".zip") || lower.ends_with(".tar.gz") || lower.ends_with(".tgz"))
        {
            return Ok((name.to_string(), url.to_string()));
        }
    }

    Err(format!(
        "No prebuilt Windows archive found in latest release of {repo}. Please use the Website button to download manually, then click Locate..."
    ))
}

fn find_file_recursive(root: &Path, target_names: &[&str]) -> Option<PathBuf> {
    let entries = std::fs::read_dir(root).ok()?;
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Some(fname) = p.file_name().and_then(|n| n.to_str()) {
                let lower = fname.to_ascii_lowercase();
                if target_names.iter().any(|t| t.to_ascii_lowercase() == lower) {
                    return Some(p);
                }
            }
        } else if p.is_dir() {
            subdirs.push(p);
        }
    }
    for sub in subdirs {
        if let Some(found) = find_file_recursive(&sub, target_names) {
            return Some(found);
        }
    }
    None
}

fn extract_archive(archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let name = archive_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if name.ends_with(".zip") {
        #[cfg(windows)]
        {
            let status = Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    &format!(
                        "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
                        archive_path.display().to_string().replace('\'', "''"),
                        dest_dir.display().to_string().replace('\'', "''"),
                    ),
                ])
                .status()
                .map_err(|e| format!("Failed to invoke Expand-Archive: {e}"))?;
            if !status.success() {
                return Err(format!("Expand-Archive failed with status {status}"));
            }
            return Ok(());
        }
        #[cfg(not(windows))]
        {
            let status = Command::new("unzip")
                .args(["-o", &archive_path.to_string_lossy(), "-d", &dest_dir.to_string_lossy()])
                .status()
                .map_err(|e| format!("Failed to invoke unzip: {e}"))?;
            if !status.success() {
                return Err(format!("unzip failed with status {status}"));
            }
            return Ok(());
        }
    }

    if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        let status = Command::new("tar")
            .args([
                "-xzf",
                &archive_path.to_string_lossy(),
                "-C",
                &dest_dir.to_string_lossy(),
            ])
            .status()
            .map_err(|e| format!("Failed to invoke tar: {e}"))?;
        if !status.success() {
            return Err(format!("tar extraction failed with status {status}"));
        }
        return Ok(());
    }

    Err(format!("Unsupported archive format: {name}"))
}

#[tauri::command]
pub async fn download_and_install_solver(solver_id: String) -> Result<SolverActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || download_and_install_solver_sync(&solver_id))
        .await
        .map_err(|e| format!("Download task panicked: {e}"))?
}

fn download_and_install_solver_sync(solver_id: &str) -> Result<SolverActionResult, String> {
    let t0 = Instant::now();
    let spec = find_spec(solver_id)
        .ok_or_else(|| format!("Unknown solver '{solver_id}'"))?;
    if spec.category != "open_source" {
        return Err(format!(
            "{} is a commercial solver. Please download it from {} and link it via Locate...",
            spec.name, spec.website_url
        ));
    }

    let agent = build_http_agent();
    let (asset_name, download_url) = if let Some(repo) = spec.github_repo {
        resolve_github_asset(&agent, repo, spec.asset_keywords)?
    } else if let Some(url) = spec.direct_archive_url {
        let fname = format!("{}.zip", spec.id.to_ascii_lowercase());
        (fname, url.to_string())
    } else {
        return Err(format!(
            "Automatic download is not configured for {}. Please open {} and use Locate...",
            spec.name, spec.website_url
        ));
    };

    let install_dir = solver_store::solver_install_dir(spec.id);
    if install_dir.exists() {
        let _ = std::fs::remove_dir_all(&install_dir);
    }
    std::fs::create_dir_all(&install_dir)
        .map_err(|e| format!("Failed to create {}: {e}", install_dir.display()))?;

    let archive_path = install_dir.join(&asset_name);
    let resp = agent
        .get(&download_url)
        .call()
        .map_err(|e| format!("Download failed from {download_url}: {e}"))?;

    let mut reader = resp.into_reader();
    let mut file = std::fs::File::create(&archive_path)
        .map_err(|e| format!("Failed to create {}: {e}", archive_path.display()))?;
    std::io::copy(&mut reader, &mut file)
        .map_err(|e| format!("Failed to write archive: {e}"))?;
    let _ = file.flush();
    drop(file);

    extract_archive(&archive_path, &install_dir)?;
    let _ = std::fs::remove_file(&archive_path);

    let bin_path = find_file_recursive(&install_dir, spec.target_files).ok_or_else(|| {
        format!(
            "Downloaded and extracted {}, but could not find {:?} inside {}. Use Locate... to select the binary manually.",
            asset_name,
            spec.target_files,
            install_dir.display()
        )
    })?;

    let bin_str = bin_path.display().to_string();
    solver_store::set_solver_path(spec.id, &bin_str)?;

    Ok(SolverActionResult {
        ok: true,
        solver_id: spec.id.to_string(),
        message: format!("Installed {} at {}", spec.name, bin_str),
        installed_path: Some(bin_str),
        elapsed_ms: Some(t0.elapsed().as_secs_f64() * 1000.0),
    })
}

#[tauri::command]
pub fn locate_solver_binary(solver_id: String, path: String) -> Result<SolverActionResult, String> {
    let pb = PathBuf::from(&path);
    if !pb.is_file() {
        return Err(format!("Selected path is not an existing file: {path}"));
    }
    let id = find_spec(&solver_id).map(|s| s.id).unwrap_or(&solver_id);
    solver_store::set_solver_path(id, &path)?;
    Ok(SolverActionResult {
        ok: true,
        solver_id: id.to_string(),
        message: format!("Linked {id} to {path}"),
        installed_path: Some(path),
        elapsed_ms: None,
    })
}

#[tauri::command]
pub fn remove_installed_solver(solver_id: String) -> Result<SolverActionResult, String> {
    let id = find_spec(&solver_id).map(|s| s.id).unwrap_or(&solver_id);
    solver_store::remove_solver_path(id)?;
    let dir = solver_store::solver_install_dir(id);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)
            .map_err(|e| format!("Failed to remove {}: {e}", dir.display()))?;
    }
    Ok(SolverActionResult {
        ok: true,
        solver_id: id.to_string(),
        message: format!("Removed {id} from FIRMA managed solvers."),
        installed_path: None,
        elapsed_ms: None,
    })
}

#[tauri::command]
pub async fn test_installed_solver(solver_id: String) -> Result<SolverActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let t0 = Instant::now();
        let src = r#"
model SmokeTest
vars
  x >= 0
  y >= 0
minimize Cost:
  x + 2 * y
subject to
  Demand: x + y >= 3
end
"#;
        let prog = parse_firma(src).map_err(|e| format!("Smoke test parse error: {e}"))?;
        let model = compile_program(&prog, CompileContext::default())
            .map_err(|e| format!("Smoke test compile error: {e}"))?;
        let resp = solve_with_fosi(&model, &solver_id, &BridgeConfig::default());
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        let ok = matches!(resp.status, SolveStatus::Optimal | SolveStatus::Suboptimal)
            && resp.objective.map(|v| (v - 3.0).abs() < 1e-3).unwrap_or(false);
        let msg = if ok {
            format!(
                "PASS ({:?}, obj = {:.6}, {:.1} ms)",
                resp.status,
                resp.objective.unwrap_or(f64::NAN),
                ms
            )
        } else {
            let tail = resp.logs.last().cloned().unwrap_or_default();
            format!(
                "FAILED ({:?}, obj = {:?}): {}",
                resp.status, resp.objective, tail
            )
        };
        Ok(SolverActionResult {
            ok,
            solver_id,
            message: msg,
            installed_path: None,
            elapsed_ms: Some(ms),
        })
    })
    .await
    .map_err(|e| format!("Test task error: {e}"))?
}

// ============================================================================
// Ecosystem Solvers & Optimization Packages (234 FelooPy Engines — On-Demand)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EcosystemStatus {
    pub python_available: bool,
    pub python_version: Option<String>,
    pub julia_available: bool,
    pub julia_version: Option<String>,
    /// Lowercase PyPI package name -> installed version
    pub installed_pypi: std::collections::HashMap<String, String>,
    /// Lowercase Julia package name -> installed
    pub installed_julia: Vec<String>,
    /// Lowercase slug -> linked local binary path
    pub linked_paths: std::collections::HashMap<String, String>,
}

fn find_python_cmd() -> Option<(String, Vec<String>, String)> {
    #[cfg(windows)]
    let candidates: &[(&str, &[&str])] = &[("py", &["-3"]), ("python", &[]), ("python3", &[])];
    #[cfg(not(windows))]
    let candidates: &[(&str, &[&str])] = &[("python3", &[]), ("python", &[])];

    for (cmd, prefix) in candidates {
        let mut c = Command::new(cmd);
        c.args(*prefix).arg("--version");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        if let Ok(out) = c.output() {
            if out.status.success() {
                let ver = String::from_utf8_lossy(&out.stdout)
                    .trim()
                    .to_string();
                let ver = if ver.is_empty() {
                    String::from_utf8_lossy(&out.stderr).trim().to_string()
                } else {
                    ver
                };
                return Some((
                    cmd.to_string(),
                    prefix.iter().map(|s| s.to_string()).collect(),
                    ver.trim_start_matches("Python ").to_string(),
                ));
            }
        }
    }
    None
}

fn find_julia_version() -> Option<String> {
    let mut c = Command::new("julia");
    c.arg("--version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    let out = c.output().ok()?;
    if out.status.success() {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        Some(s.trim_start_matches("julia version ").to_string())
    } else {
        None
    }
}

fn is_safe_pkg_token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/'))
}

#[tauri::command]
pub async fn check_ecosystem_packages() -> Result<EcosystemStatus, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut installed_pypi = std::collections::HashMap::new();
        let (python_available, python_version) = if let Some((cmd, prefix, ver)) = find_python_cmd()
        {
            let mut c = Command::new(&cmd);
            c.args(&prefix)
                .args(["-m", "pip", "list", "--format=json"]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                c.creation_flags(0x08000000);
            }
            if let Ok(out) = c.output() {
                if out.status.success() {
                    if let Ok(arr) = serde_json::from_slice::<Vec<serde_json::Value>>(&out.stdout) {
                        for item in arr {
                            if let (Some(name), Some(v)) = (
                                item.get("name").and_then(|x| x.as_str()),
                                item.get("version").and_then(|x| x.as_str()),
                            ) {
                                let norm = name.to_ascii_lowercase().replace('_', "-");
                                installed_pypi.insert(norm.clone(), v.to_string());
                                installed_pypi.insert(name.to_ascii_lowercase(), v.to_string());
                            }
                        }
                    }
                }
            }
            (true, Some(ver))
        } else {
            (false, None)
        };

        let julia_version = find_julia_version();
        let julia_available = julia_version.is_some();
        let mut installed_julia = Vec::new();
        if julia_available {
            let mut c = Command::new("julia");
            c.args([
                "-e",
                "using Pkg; for (_, dep) in Pkg.dependencies(); dep.is_direct_dep && println(dep.name); end",
            ]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                c.creation_flags(0x08000000);
            }
            if let Ok(out) = c.output() {
                if out.status.success() {
                    for line in String::from_utf8_lossy(&out.stdout).lines() {
                        let t = line.trim();
                        if !t.is_empty() {
                            installed_julia.push(t.to_ascii_lowercase());
                        }
                    }
                }
            }
        }

        let linked_paths = solver_store::load_solver_paths();

        Ok(EcosystemStatus {
            python_available,
            python_version,
            julia_available,
            julia_version,
            installed_pypi,
            installed_julia,
            linked_paths,
        })
    })
    .await
    .map_err(|e| format!("Ecosystem check error: {e}"))?
}

#[tauri::command]
pub async fn install_ecosystem_package(
    slug: String,
    name: String,
    lang: String,
    pypi: Option<String>,
    repo: Option<String>,
) -> Result<SolverActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let t0 = Instant::now();
        let lang_l = lang.to_ascii_lowercase();

        if lang_l == "python" {
            let (cmd, prefix, _) = find_python_cmd().ok_or_else(|| {
                "Python 3 was not found on PATH. Please install Python 3 from python.org first."
                    .to_string()
            })?;

            let target = if let Some(pkg) = pypi.as_deref().filter(|s| !s.trim().is_empty()) {
                let pkg = pkg.trim();
                if !is_safe_pkg_token(pkg) {
                    return Err(format!("Invalid PyPI package identifier: {pkg}"));
                }
                pkg.to_string()
            } else if let Some(r) = repo.as_deref().filter(|s| !s.trim().is_empty()) {
                let r = r.trim();
                if !is_safe_pkg_token(r) {
                    return Err(format!("Invalid GitHub repository identifier: {r}"));
                }
                format!("git+https://github.com/{r}.git")
            } else {
                return Err(format!(
                    "{name} does not publish a PyPI wheel. Please open its Website / GitHub page to install manually."
                ));
            };

            let mut c = Command::new(&cmd);
            c.args(&prefix)
                .args(["-m", "pip", "install", "--user", "--upgrade", &target]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                c.creation_flags(0x08000000);
            }
            let out = c
                .output()
                .map_err(|e| format!("Failed to run pip install: {e}"))?;
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            if out.status.success() {
                return Ok(SolverActionResult {
                    ok: true,
                    solver_id: slug,
                    message: format!("Installed {name} ({target}) via pip in {:.1}s", ms / 1000.0),
                    installed_path: Some(format!("pip:{target}")),
                    elapsed_ms: Some(ms),
                });
            } else {
                let err_txt = String::from_utf8_lossy(&out.stderr);
                let tail: String = err_txt
                    .lines()
                    .rev()
                    .take(4)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join(" | ");
                return Ok(SolverActionResult {
                    ok: false,
                    solver_id: slug,
                    message: format!("pip install {target} failed: {tail}"),
                    installed_path: None,
                    elapsed_ms: Some(ms),
                });
            }
        }

        if lang_l == "julia" {
            if find_julia_version().is_none() {
                return Err(
                    "Julia was not found on PATH. Please install Julia from julialang.org first."
                        .to_string(),
                );
            }
            let pkg_name = name.trim().trim_end_matches(".jl").to_string();
            if !is_safe_pkg_token(&pkg_name) {
                return Err(format!("Invalid Julia package name: {pkg_name}"));
            }
            let mut c = Command::new("julia");
            c.args(["-e", &format!("using Pkg; Pkg.add(\"{pkg_name}\")")]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                c.creation_flags(0x08000000);
            }
            let out = c
                .output()
                .map_err(|e| format!("Failed to run julia Pkg.add: {e}"))?;
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            if out.status.success() {
                return Ok(SolverActionResult {
                    ok: true,
                    solver_id: slug,
                    message: format!("Installed Julia package {pkg_name} in {:.1}s", ms / 1000.0),
                    installed_path: Some(format!("julia:{pkg_name}")),
                    elapsed_ms: Some(ms),
                });
            } else {
                let err_txt = String::from_utf8_lossy(&out.stderr);
                let tail: String = err_txt
                    .lines()
                    .rev()
                    .take(3)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join(" | ");
                return Ok(SolverActionResult {
                    ok: false,
                    solver_id: slug,
                    message: format!("Julia Pkg.add(\"{pkg_name}\") failed: {tail}"),
                    installed_path: None,
                    elapsed_ms: Some(ms),
                });
            }
        }

        Err(format!(
            "{name} ({lang}) is a native/compiled package. Download it from its official website/repository and link the binary via Locate..."
        ))
    })
    .await
    .map_err(|e| format!("Install task error: {e}"))?
}

#[tauri::command]
pub async fn uninstall_ecosystem_package(
    slug: String,
    name: String,
    lang: String,
    pypi: Option<String>,
) -> Result<SolverActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let t0 = Instant::now();
        let lang_l = lang.to_ascii_lowercase();
        let _ = solver_store::remove_solver_path(&slug);

        if lang_l == "python" {
            if let Some(pkg) = pypi.as_deref().filter(|s| !s.trim().is_empty()) {
                let pkg = pkg.trim();
                if !is_safe_pkg_token(pkg) {
                    return Err(format!("Invalid PyPI package identifier: {pkg}"));
                }
                if let Some((cmd, prefix, _)) = find_python_cmd() {
                    let mut c = Command::new(&cmd);
                    c.args(&prefix).args(["-m", "pip", "uninstall", "-y", pkg]);
                    #[cfg(windows)]
                    {
                        use std::os::windows::process::CommandExt;
                        c.creation_flags(0x08000000);
                    }
                    let out = c
                        .output()
                        .map_err(|e| format!("Failed to run pip uninstall: {e}"))?;
                    let ms = t0.elapsed().as_secs_f64() * 1000.0;
                    return Ok(SolverActionResult {
                        ok: out.status.success(),
                        solver_id: slug,
                        message: if out.status.success() {
                            format!("Uninstalled {name} ({pkg}) via pip.")
                        } else {
                            format!(
                                "pip uninstall {pkg} failed: {}",
                                String::from_utf8_lossy(&out.stderr).trim()
                            )
                        },
                        installed_path: None,
                        elapsed_ms: Some(ms),
                    });
                }
            }
        }

        if lang_l == "julia" && find_julia_version().is_some() {
            let pkg_name = name.trim().trim_end_matches(".jl").to_string();
            if is_safe_pkg_token(&pkg_name) {
                let mut c = Command::new("julia");
                c.args(["-e", &format!("using Pkg; Pkg.rm(\"{pkg_name}\")")]);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    c.creation_flags(0x08000000);
                }
                let out = c
                    .output()
                    .map_err(|e| format!("Failed to run julia Pkg.rm: {e}"))?;
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                return Ok(SolverActionResult {
                    ok: out.status.success(),
                    solver_id: slug,
                    message: if out.status.success() {
                        format!("Removed Julia package {pkg_name}.")
                    } else {
                        format!(
                            "Julia Pkg.rm failed: {}",
                            String::from_utf8_lossy(&out.stderr).trim()
                        )
                    },
                    installed_path: None,
                    elapsed_ms: Some(ms),
                });
            }
        }

        Ok(SolverActionResult {
            ok: true,
            solver_id: slug,
            message: format!("Unlinked {name} from FIRMA."),
            installed_path: None,
            elapsed_ms: Some(t0.elapsed().as_secs_f64() * 1000.0),
        })
    })
    .await
    .map_err(|e| format!("Uninstall task error: {e}"))?
}
