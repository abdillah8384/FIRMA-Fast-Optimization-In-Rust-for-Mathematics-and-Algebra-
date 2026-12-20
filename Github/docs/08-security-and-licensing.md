# 08 — Security & Licensing

## 1. License
FIRMA v0.4.x is free and open-source software released under the **MIT License** (see [`LICENSE`](../LICENSE)), like every earlier version. There are no license keys, paid tiers or feature gates: all features, including the commercial-solver plugins, Digital Twin, Robust/DRO and HPC tooling, are available to everyone. Commercial solvers such as Gurobi or CPLEX still need their own vendor licenses.

For integrity of downloaded binaries, release-artifact verification (`SHA256SUMS.txt`) and the hardening measures in FIRMA Studio, see [`SECURITY.md`](../SECURITY.md).

## 2. AI & Model Security Controls
- **Prompt-Injection Isolation:** External user text is strictly separated from `.frm` AST and compiler calls; no LLM output can execute shell commands or bypass `@hard` constraint locks.
- **Zero-Data-Retention Mode:** Enterprise deployments support local on-premise LLMs (e.g., via Ollama/vLLM/Strata OpenAI-compatible endpoints) or fully deterministic offline Rust mode so proprietary cost coefficients and supply-chain data never leave the corporate network.
- **RBAC & Immutable Audit Trail:** Every REST/MCP request records tenant ID, user role (`Viewer`, `Modeler`, `Operator`, `Admin`), model SHA-256 hash, solver used, and verification certificate.
