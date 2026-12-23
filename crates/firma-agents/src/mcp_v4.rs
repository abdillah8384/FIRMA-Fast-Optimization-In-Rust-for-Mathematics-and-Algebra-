//! FIRMA v0.4.0 MCP JSON-RPC 2.0 Server (`firma-engine-mcp`).

use serde_json::{json, Value};

use crate::harness2::{
    default_reserved_scripts, plan_for, validate_tree, HarnessTree, RecursionMode, SurfaceSpec,
};
use crate::infeasibility::{diagnose_and_plan_repair, IisConflict};
use crate::protocol::{GuardrailPolicy, ModelFingerprint};
use crate::solver_router::route_solver;

/// Handles MCP JSON-RPC 2.0 requests for FIRMA v0.4.0 (`initialize`, `tools/list`, `tools/call`).
pub fn handle_mcp_v4_jsonrpc(req: &Value) -> Value {
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");

    match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": "2024-11-05",
                "serverInfo": {
                    "name": "firma-engine-mcp",
                    "product": "FIRMA v0.5.0",
                    "version": "0.5.0"
                },
                "capabilities": { "tools": {} }
            }
        }),
        "tools/list" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "tools": [
                    {
                        "name": "firma_route_solver",
                        "description": "Select the optimal solver and fallback chain across all FOSI solvers (including free open-source and GPU backends) given a model structural fingerprint.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "fingerprint": { "type": "object" },
                                "available_solvers": { "type": "array", "items": { "type": "string" } }
                            },
                            "required": ["fingerprint", "available_solvers"]
                        }
                    },
                    {
                        "name": "firma_diagnose_iis",
                        "description": "Diagnose an Irreducible Inconsistent Subsystem (IIS) and plan bounded @soft-only elastic repair while locking @hard safety constraints.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "conflicts": { "type": "array" },
                                "priority_order": { "type": "array", "items": { "type": "string" } },
                                "guardrail": { "type": "object" }
                            },
                            "required": ["conflicts"]
                        }
                    },
                    {
                        "name": "firma_compare_syntax",
                        "description": "Return key syntactic & architectural differences between FIRMA v0.5.0 and Pyomo, JuMP, AIMMS, AMPL/AMPL AI, GAMS, PuLP, or MATLAB.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "target_language": { "type": "string" }
                            },
                            "required": ["target_language"]
                        }
                    },
                    {
                        "name": "firma_harness2_validate",
                        "description": "Validate a Harness² c1..c8 component tree (skills, sub_agents, scripts, plugins, hooks.json) against the FIRMA v0.5.0 editable surface.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "tree": { "type": "object" },
                                "allow_subagents": { "type": "boolean" }
                            },
                            "required": ["tree"]
                        }
                    },
                    {
                        "name": "firma_harness2_plan",
                        "description": "Compute the deterministic Propose–Probe–Compose execution budget (R=4k rollouts, P=3k improvement stages) and stage labels for parallel or sequential Harness² recursion.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "mode": { "type": "string" },
                                "k": { "type": "integer" }
                            },
                            "required": ["mode", "k"]
                        }
                    }
                ]
            }
        }),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or(Value::Null);
            let tool = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));

            let payload = match tool {
                "firma_route_solver" => {
                    let fp: Result<ModelFingerprint, _> =
                        serde_json::from_value(args.get("fingerprint").cloned().unwrap_or(Value::Null));
                    let avail: Vec<String> = args
                        .get("available_solvers")
                        .and_then(|v| serde_json::from_value(v.clone()).ok())
                        .unwrap_or_default();
                    match fp {
                        Ok(f) => serde_json::to_value(route_solver(&f, &avail)).unwrap_or(Value::Null),
                        Err(e) => json!({ "error": format!("Invalid fingerprint: {e}") }),
                    }
                }
                "firma_diagnose_iis" => {
                    let conflicts: Vec<IisConflict> = args
                        .get("conflicts")
                        .and_then(|v| serde_json::from_value(v.clone()).ok())
                        .unwrap_or_default();
                    let priority: Vec<String> = args
                        .get("priority_order")
                        .and_then(|v| serde_json::from_value(v.clone()).ok())
                        .unwrap_or_default();
                    let guardrail: GuardrailPolicy = args
                        .get("guardrail")
                        .and_then(|v| serde_json::from_value(v.clone()).ok())
                        .unwrap_or_default();
                    serde_json::to_value(diagnose_and_plan_repair(&conflicts, &priority, &guardrail))
                        .unwrap_or(Value::Null)
                }
                "firma_compare_syntax" => {
                    let lang = args
                        .get("target_language")
                        .and_then(|v| v.as_str())
                        .unwrap_or("GAMS");
                    json!({
                        "firma_v050": "Native AOT Rust (<5 ms startup), zero semicolons, single-pass equations, chained bounds (a<=x<=b), [i in I | cond], Unicode math, native SOCP/SDP/CVaR/Bilevel/Robust, compiler-in-the-loop verification, embedded pure-Rust Harness² recursive agent engine, and unified CPU/GPU open-source + commercial FOSI solvers.",
                        "compared_against": lang,
                        "reference_doc": "docs/02-syntax-comparison.md"
                    })
                }
                "firma_harness2_validate" => {
                    let tree: Result<HarnessTree, _> =
                        serde_json::from_value(args.get("tree").cloned().unwrap_or(Value::Null));
                    let allow_subagents = args
                        .get("allow_subagents")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    match tree {
                        Ok(t) => match validate_tree(
                            &SurfaceSpec::firma_default(),
                            &t,
                            allow_subagents,
                            None,
                            &default_reserved_scripts(),
                        ) {
                            Ok(census) => json!({ "valid": true, "census": census }),
                            Err(err) => json!({ "valid": false, "error": err }),
                        },
                        Err(e) => json!({ "valid": false, "error": format!("Invalid tree: {e}") }),
                    }
                }
                "firma_harness2_plan" => {
                    let mode_str = args.get("mode").and_then(|v| v.as_str()).unwrap_or("parallel");
                    let k = args.get("k").and_then(|v| v.as_u64()).unwrap_or(1) as usize;
                    match RecursionMode::parse(mode_str) {
                        Some(mode) => serde_json::to_value(plan_for(mode, k)).unwrap_or(Value::Null),
                        None => json!({ "error": format!("Unknown mode '{mode_str}'; expected 'parallel' or 'sequential'") }),
                    }
                }
                _ => json!({ "error": format!("Unknown FIRMA v0.4.0 MCP tool '{tool}'") }),
            };

            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "content": [{ "type": "text", "text": payload.to_string() }]
                }
            })
        }
        _ => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("Method not found: {method}") }
        }),
    }
}
