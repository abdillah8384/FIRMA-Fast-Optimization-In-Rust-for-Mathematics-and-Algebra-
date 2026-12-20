# 07 — REST API, Streaming Telemetry & MCP JSON-RPC 2.0 Specification

## 1. Enterprise REST API (`FIRMAc serve`)
All v0.3.1 endpoints remain supported under `/api/v1/*`, augmented with **v0.4.0 Agentic & Licensing endpoints**:

| Method | Endpoint | Description |
|---|---|---|
| `GET` | `/api/v1/health` | Engine health, license tier/status, active agents, threads |
| `GET` | `/api/v1/solvers` | Live 20-solver FOSI registry & availability |
| `POST` | `/api/v1/solve` | Direct compile + solve (nominal or robust) |
| `POST` | `/api/v1/agents/run` | **New v0.4.0:** Full multi-agent verified pipeline (Formulate/Verify → Route → Solve → IIS Repair → Explain) |
| `POST` | `/api/v1/agents/diagnose` | **New v0.4.0:** Run IIS infeasibility & numerical conditioning diagnosis |
| `POST` | `/api/v1/agents/explain` | **New v0.4.0:** Generate executive shadow-price & binding-constraint report |
| `GET` | `/api/v1/agents/trace/{run_id}` | **New v0.4.0:** Retrieve immutable Blackboard audit trail for a run |
| `POST` | `/api/v1/twins` & `/{id}/telemetry` | Digital Twin registration & closed-loop cycle |
| `POST` | `/api/v1/sweep` & `/hpc/manifest` | HPC Hypercube parallel sweep & Slurm/PBS/K8s manifest generation |
| `POST` | `/api/v1/mcp` | **MCP JSON-RPC 2.0 Server** (`FIRMA-engine-mcp` v0.4.0) |

---

## 2. MCP JSON-RPC 2.0 Tool Catalog (`mcp_v4.rs`)

FIRMA v0.4.0 expands the MCP server (`protocolVersion: "2024-11-05"`) from 4 tools to **8 commercial agentic tools**:

1. `FIRMA_validate` — Parse & compile `.frm`/`.frm`, return problem class, dimensions, `@hard`/`@soft` audit, and recommended solvers.
2. `FIRMA_agent_solve` — Run the full multi-agent orchestrator with meta-solver routing, KKT verification, and optional bounded IIS repair.
3. `FIRMA_diagnose_iis` — Isolate conflicting constraints and propose minimal `@soft` relaxations.
4. `FIRMA_robust_solve` — Reformulate under Box/Budgeted/Ellipsoidal/Chance/DRO uncertainty and solve.
5. `FIRMA_explain_duals` — Translate primal solution, shadow prices, and reduced costs into structured operator/executive briefs.
6. `FIRMA_route_solver` — Explain which of the 20 FOSI solvers is optimal for a given model fingerprint and why.
7. `FIRMA_list_solvers` — Return live availability and capabilities of all 20 FOSI solvers.
8. `FIRMA_compare_syntax` — Translate or compare a model snippet between FIRMA and GAMS, AMPL, AIMMS, Julia/JuMP, Pyomo, or MATLAB.

### Authentication & RBAC Headers
When the server is exposed beyond `127.0.0.1`, endpoints require `Authorization: Bearer <API_KEY>` or `X-API-Key: <KEY>`, using a key you configure for your own deployment. No FIRMA license key is involved.
