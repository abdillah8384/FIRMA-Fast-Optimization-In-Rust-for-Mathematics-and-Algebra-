//! FIRMA Self-Diagnostics & Auto-Repair Agent
//! Automatically checks the installed FIRMA release for bugs (compiler, solver
//! libraries, model syntax, update status), detects internet / Cloud AI or Local
//! embedded AI (Ollama / LM Studio / Strata), and runs compiler-in-the-loop repair.

use std::time::Duration;

use firma_fosi::discover_all_solvers;
use firma_syntax::parse_firma;
use serde::{Deserialize, Serialize};

use crate::updater::{check_for_update, UpdateInfo};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticIssue {
    pub id: String,
    pub severity: String, // "critical" | "warning" | "info"
    pub category: String, // "model" | "solver" | "update" | "ai" | "runtime"
    pub title: String,
    pub detail: String,
    pub auto_fixable: bool,
    pub suggested_action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticReport {
    pub firma_version: String,
    pub checked_at_epoch: u64,
    pub internet_online: bool,
    pub cloud_ai_configured: bool,
    pub local_ai_endpoint: Option<String>,
    pub local_ai_model: Option<String>,
    pub recommended_mode: String, // "cloud_ai" | "local_ai" | "deterministic"
    pub available_solvers: usize,
    pub total_solvers: usize,
    pub update_available: bool,
    pub latest_version: Option<String>,
    pub issues: Vec<DiagnosticIssue>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoRepairResult {
    pub ok: bool,
    pub engine_used: String, // "cloud_ai" | "local_ai" | "deterministic"
    pub verified_by_compiler: bool,
    pub repaired_code: Option<String>,
    pub applied_fixes: Vec<String>,
    pub remaining_error: Option<String>,
    pub summary: String,
}

fn now_epoch() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Probe known local/embedded OpenAI-compatible AI endpoints (Ollama, LM Studio, Strata).
fn detect_local_ai() -> (Option<String>, Option<String>) {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_millis(600))
        .timeout_read(Duration::from_millis(1200))
        .build();

    let candidates = [
        "http://localhost:11434/v1",
        "http://127.0.0.1:11434/v1",
        "http://localhost:1234/v1",
        "http://localhost:8080/v1",
    ];

    for base in candidates {
        let models_url = format!("{base}/models");
        if let Ok(resp) = agent.get(&models_url).call() {
            if let Ok(json) = resp.into_json::<serde_json::Value>() {
                let model = json
                    .get("data")
                    .and_then(|d| d.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|m| m.get("id"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "qwen2.5-coder:3b".to_string());
                return (Some(base.to_string()), Some(model));
            }
        }
    }
    (None, None)
}

fn read_saved_ai_config() -> Option<(String, String, String, String)> {
    let path = dirs::config_dir()?.join("firma-studio").join("ai_config.json");
    let raw = std::fs::read_to_string(path).ok()?;
    let json: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let provider = json.get("provider")?.as_str()?.to_string();
    let base_url = json.get("base_url").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let api_key = json.get("api_key").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let model = json.get("model").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if api_key.trim().is_empty() && provider != "local" {
        return None;
    }
    Some((provider, base_url, api_key, model))
}

/// Deterministic offline fixer for common `.frm` syntax bugs.
pub fn deterministic_repair_source(code: &str) -> (String, Vec<String>) {
    let mut fixes = Vec::new();
    let mut out = code.replace("\r\n", "\n");

    if out.contains("=e=") || out.contains("=l=") || out.contains("=g=") {
        out = out
            .replace("=e=", "==")
            .replace("=l=", "<=")
            .replace("=g=", ">=");
        fixes.push("Converted GAMS relational operators (=e=, =l=, =g=) to FIRMA operators (==, <=, >=).".to_string());
    }

    let mut stripped_semicolons = 0usize;
    let lines: Vec<String> = out
        .lines()
        .map(|l| {
            let trimmed = l.trim_end();
            if trimmed.ends_with(';') && !trimmed.trim_start().starts_with("//") {
                stripped_semicolons += 1;
                trimmed.trim_end_matches(';').to_string()
            } else {
                l.to_string()
            }
        })
        .collect();
    if stripped_semicolons > 0 {
        out = lines.join("\n");
        fixes.push(format!("Removed {stripped_semicolons} unnecessary trailing semicolon(s)."));
    }

    let has_model = out.lines().any(|l| l.trim_start().starts_with("model "));
    let has_end = out.lines().any(|l| l.trim() == "end");
    if has_model && !has_end {
        out.push_str("\nend\n");
        fixes.push("Added missing `end` keyword to close the model block.".to_string());
    }

    (out, fixes)
}

fn call_openai_compatible_repair(
    base_url: &str,
    api_key: &str,
    model: &str,
    code: &str,
    error_msg: &str,
) -> Result<String, String> {
    let endpoint = format!("{}/chat/completions", base_url.trim_end_matches('/'));
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(60))
        .build();

    let sys = "You are the FIRMA v0.4.0 Self-Repair Compiler Agent. Fix ALL syntax/modeling bugs in the provided `.frm` code. Return ONLY the corrected `.frm` source code inside a single ```firma ... ``` block. No semicolons, use == <= >=, keep model ... end.";
    let user = format!("Error detected:\n{error_msg}\n\nBroken FIRMA model:\n```firma\n{code}\n```");

    let body = serde_json::json!({
        "model": model,
        "temperature": 0.0,
        "messages": [
            { "role": "system", "content": sys },
            { "role": "user", "content": user }
        ]
    });

    let mut req = agent
        .post(&endpoint)
        .set("Content-Type", "application/json");
    if !api_key.trim().is_empty() {
        req = req.set("Authorization", &format!("Bearer {}", api_key.trim()));
    }

    let resp = req
        .send_json(body)
        .map_err(|e| format!("AI repair request failed ({endpoint}): {e}"))?;
    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| format!("Invalid AI repair JSON: {e}"))?;
    let content = json
        .get("choices")
        .and_then(|c| c.as_array())
        .and_then(|arr| arr.first())
        .and_then(|item| item.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| "AI response missing message content".to_string())?;

    Ok(extract_code_block(content))
}

fn extract_code_block(text: &str) -> String {
    if let Some(start) = text.find("```") {
        let after_ticks = &text[start + 3..];
        let body_start = after_ticks.find('\n').map(|i| i + 1).unwrap_or(0);
        let body = &after_ticks[body_start..];
        if let Some(end) = body.find("```") {
            return body[..end].trim().to_string();
        }
    }
    text.trim().to_string()
}

#[tauri::command]
pub async fn run_self_diagnostics(current_code: Option<String>) -> Result<DiagnosticReport, String> {
    let update_res: Result<UpdateInfo, String> = check_for_update().await;

    tauri::async_runtime::spawn_blocking(move || {
        let mut issues = Vec::new();
        let (internet_online, update_available, latest_version) = match &update_res {
            Ok(info) => (true, info.update_available, Some(info.latest_version.clone())),
            Err(_) => (false, false, None),
        };

        if update_available {
            if let Some(ref lv) = latest_version {
                issues.push(DiagnosticIssue {
                    id: "update-available".into(),
                    severity: "info".into(),
                    category: "update".into(),
                    title: format!("New FIRMA release available ({lv})"),
                    detail: "A newer release was found on https://abdillah8384.github.io/ or GitHub Releases.".into(),
                    auto_fixable: true,
                    suggested_action: "Click Update in the top toolbar to download and install automatically.".into(),
                });
            }
        }

        // Solver health check
        let solvers = discover_all_solvers();
        let total_solvers = solvers.len();
        let available_solvers = solvers.iter().filter(|s| s.available).count();
        if available_solvers < 3 {
            issues.push(DiagnosticIssue {
                id: "solver-low".into(),
                severity: "warning".into(),
                category: "solver".into(),
                title: "Few solvers detected".into(),
                detail: format!("Only {available_solvers}/{total_solvers} FOSI solvers are currently available. Check solvers/bin or FIRMA_SOLVER_DIR."),
                auto_fixable: false,
                suggested_action: "Install HiGHS/Ipopt DLLs or free open-source solvers (Bonmin, SCIP, CBC, Couenne).".into(),
            });
        }

        // Model syntax check
        if let Some(code) = current_code.filter(|c| !c.trim().is_empty()) {
            if let Err(err) = parse_firma(&code) {
                issues.push(DiagnosticIssue {
                    id: "model-syntax".into(),
                    severity: "critical".into(),
                    category: "model".into(),
                    title: "Model syntax/parse bug detected".into(),
                    detail: err.to_string(),
                    auto_fixable: true,
                    suggested_action: "Run Auto-Repair Agent to fix and verify the model with the Rust compiler.".into(),
                });
            }
        }

        // Detect Local & Cloud AI availability
        let (local_ai_endpoint, local_ai_model) = detect_local_ai();
        let saved_ai = read_saved_ai_config();
        let cloud_ai_configured = saved_ai
            .as_ref()
            .map(|(p, _, key, _)| p != "local" && !key.trim().is_empty())
            .unwrap_or(false);

        let recommended_mode = if internet_online && cloud_ai_configured {
            "cloud_ai".to_string()
        } else if local_ai_endpoint.is_some() {
            "local_ai".to_string()
        } else {
            issues.push(DiagnosticIssue {
                id: "ai-offline".into(),
                severity: "info".into(),
                category: "ai".into(),
                title: "No Cloud or Local AI active".into(),
                detail: "Built-in deterministic Rust repair is still available offline. Start Ollama/LM Studio/Strata or configure an API key in AI Tools for full AI auto-repair.".into(),
                auto_fixable: false,
                suggested_action: "Connect internet + API key or start local AI server (Ollama :11434 / LM Studio :1234).".into(),
            });
            "deterministic".to_string()
        };

        let summary = if issues.is_empty() {
            format!(
                "All checks passed on FIRMA v{} ({available_solvers}/{total_solvers} solvers active, mode: {recommended_mode}).",
                env!("CARGO_PKG_VERSION")
            )
        } else {
            format!(
                "Found {} item(s) on FIRMA v{} ({available_solvers}/{total_solvers} solvers active, repair engine: {recommended_mode}).",
                issues.len(),
                env!("CARGO_PKG_VERSION")
            )
        };

        DiagnosticReport {
            firma_version: env!("CARGO_PKG_VERSION").to_string(),
            checked_at_epoch: now_epoch(),
            internet_online,
            cloud_ai_configured,
            local_ai_endpoint,
            local_ai_model,
            recommended_mode,
            available_solvers,
            total_solvers,
            update_available,
            latest_version,
            issues,
            summary,
        }
    })
    .await
    .map_err(|e| format!("Diagnostic task failed: {e}"))
}

#[tauri::command]
pub async fn auto_repair_bugs(code: String, error_context: Option<String>) -> Result<AutoRepairResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let initial_err = error_context
            .filter(|s| !s.trim().is_empty())
            .or_else(|| parse_firma(&code).err().map(|e| e.to_string()))
            .unwrap_or_else(|| "Review and fix any syntax or modeling bugs.".to_string());

        let mut applied_fixes = Vec::new();
        let mut engine_used = "deterministic".to_string();

        // 1. Always try fast deterministic Rust repair first
        let (det_code, det_fixes) = deterministic_repair_source(&code);
        applied_fixes.extend(det_fixes);
        if parse_firma(&det_code).is_ok() {
            return AutoRepairResult {
                ok: true,
                engine_used,
                verified_by_compiler: true,
                repaired_code: Some(det_code),
                applied_fixes,
                remaining_error: None,
                summary: "Repaired and verified cleanly using built-in deterministic Rust fixer.".into(),
            };
        }

        // 2. Try Cloud AI (if configured & online)
        if let Some((provider, base_url, api_key, model)) = read_saved_ai_config() {
            if provider != "local" && !api_key.trim().is_empty() && !base_url.trim().is_empty() {
                if let Ok(candidate) = call_openai_compatible_repair(
                    &base_url,
                    &api_key,
                    if model.is_empty() { "gpt-4o-mini" } else { &model },
                    &det_code,
                    &initial_err,
                ) {
                    engine_used = "cloud_ai".to_string();
                    let ok = parse_firma(&candidate).is_ok();
                    let remaining = parse_firma(&candidate).err().map(|e| e.to_string());
                    applied_fixes.push(format!("Applied Cloud AI ({provider}) repair."));
                    return AutoRepairResult {
                        ok,
                        engine_used,
                        verified_by_compiler: ok,
                        repaired_code: Some(candidate),
                        applied_fixes,
                        remaining_error: remaining,
                        summary: if ok {
                            "Repaired by Cloud AI and verified by FIRMA Rust compiler.".into()
                        } else {
                            "Cloud AI proposed a patch, but compiler verification still found issues.".into()
                        },
                    };
                }
            }
        }

        // 3. Try Local Embedded AI (Ollama / LM Studio / Strata)
        let (local_url, local_model) = detect_local_ai();
        if let Some(base_url) = local_url {
            let m = local_model.unwrap_or_else(|| "qwen2.5-coder:3b".to_string());
            if let Ok(candidate) = call_openai_compatible_repair(&base_url, "", &m, &det_code, &initial_err) {
                engine_used = "local_ai".to_string();
                let ok = parse_firma(&candidate).is_ok();
                let remaining = parse_firma(&candidate).err().map(|e| e.to_string());
                applied_fixes.push(format!("Applied Local AI ({m} @ {base_url}) repair."));
                return AutoRepairResult {
                    ok,
                    engine_used,
                    verified_by_compiler: ok,
                    repaired_code: Some(candidate),
                    applied_fixes,
                    remaining_error: remaining,
                    summary: if ok {
                        "Repaired by Local Embedded AI and verified by FIRMA Rust compiler.".into()
                    } else {
                        "Local AI proposed a patch, but compiler verification still found issues.".into()
                    },
                };
            }
        }

        let rem = parse_firma(&det_code).err().map(|e| e.to_string());
        AutoRepairResult {
            ok: false,
            engine_used,
            verified_by_compiler: false,
            repaired_code: if det_code != code { Some(det_code) } else { None },
            applied_fixes,
            remaining_error: rem,
            summary: "Applied deterministic fixes, but remaining issues require an active Cloud AI or Local AI server.".into(),
        }
    })
    .await
    .map_err(|e| format!("Auto-repair task failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_fixer_cleans_gams_ops_and_semicolons() {
        let broken = "model Test\nvars\n  x >= 0;\nminimize Obj: x;\nsubject to\n  C1: x =g= 1;\n";
        let (fixed, fixes) = deterministic_repair_source(broken);
        assert!(fixed.contains(">="));
        assert!(!fixed.contains("=g="));
        assert!(fixed.contains("end"));
        assert!(!fixes.is_empty());
    }
}
