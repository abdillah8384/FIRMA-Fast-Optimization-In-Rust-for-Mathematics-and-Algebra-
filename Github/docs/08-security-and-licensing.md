# 08 — Security, Commercial Licensing & IP Protection

## 1. Cryptographic Commercial License Manager (`firma_agents::licensing`)
To protect FIRMA v0.4.0 as closed-source commercial software, every binary embeds a zero-dependency **Ed25519 Offline License Verifier**:
- **License File (`FIRMA.lic`):** JSON payload containing `license_id`, `customer`, `tier` (`Pro`, `Enterprise`, `HpcCluster`, `Oem`, `AcademicEval`), `max_seats`, `max_cores`, `allowed_features`, `machine_fingerprint` (optional for node-locked), `issued_at`, and `expires_at`, paired with an **Ed25519 digital signature** verified against the compiled-in vendor public key.
- **Air-Gapped Friendly:** Industrial plants, defense contractors, and utilities can run FIRMA completely offline without phone-home telemetry.
- **Feature Gating:**
  - `core_aml` — Base compiler & native/open-source solvers
  - `agent_runtime` — 11-agent orchestrator, IIS repair & executive reporter
  - `commercial_fosi` — Dynamic C-API plugins (Gurobi, CPLEX, MOSEK, Xpress, COPT, KNITRO, CONOPT)
  - `digital_twin_dro` — Closed-loop Digital Twin & Robust/DRO counterparts
  - `hpc_cluster` — Slurm/PBS/K8s multi-node sweeps & NVIDIA cuOpt

## 2. AI & Model Security Controls
- **Prompt-Injection Isolation:** External user text is strictly separated from `.frm` AST and compiler calls; no LLM output can execute shell commands or bypass `@hard` constraint locks.
- **Zero-Data-Retention Mode:** Enterprise deployments support local on-premise LLMs (e.g., via Ollama/vLLM/Strata OpenAI-compatible endpoints) or fully deterministic offline Rust mode so proprietary cost coefficients and supply-chain data never leave the corporate network.
- **RBAC & Immutable Audit Trail:** Every REST/MCP request records tenant ID, user role (`Viewer`, `Modeler`, `Operator`, `Admin`), model SHA-256 hash, solver used, and verification certificate.
