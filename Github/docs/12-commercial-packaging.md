# 12 — Commercial Packaging, Editions & Migration from FIRMA v0.3.1

## 1. Commercial Product Tiers

| Feature | **Academic Eval** *(Restricted)* | **FIRMA Pro** *(Workstation)* | **FIRMA Enterprise** *(Floating/Server)* | **FIRMA HPC / OEM** *(Cluster/Embedded)* |
|---|---|---|---|---|
| **Compiler & Native Solvers** (`HiGHS`, `Ipopt`, `Clarabel`, `RAHPR`) | Included | Included | Included | Included |
| **FIRMA Studio Desktop IDE** | Included | Included | Included | Custom White-Label |
| **11-Agent Verified Runtime & IIS Repair** | Limited | Local Copilot | Full Autonomous + MCP | Distributed Cluster |
| **Commercial Solver Plugins** (`Gurobi`, `CPLEX`, `MOSEK`, etc.) | — | Add-on | Included | Included |
| **Digital Twin Hub & Robust/DRO Engine** | — | Single Twin | Multi-Tenant Unlimited | High-Availability + GPU |
| **Air-Gapped Offline License (`FIRMA.lic`)** | Time-limited | Node-locked | Floating Server | Site / OEM Royalty |
| **SLA & Priority Engineering Support** | Community | Business Hours | 24×7 Enterprise SLA | Dedicated OR Architect |

## 2. Migration Path from Open-Access FIRMA v0.3.1
1. Existing `.frm` models run **unchanged** under `FIRMAc run model.frm`.
2. To adopt v0.4.0 agentic capabilities, rename to `.frm` (optional) and add `@hard`/`@soft` annotations plus an `agent { ... }` block.
3. Replace MIT open-access binaries with signed commercial installers and install `FIRMA.lic` at `~/.FIRMA/FIRMA.lic` or via `FIRMA_LICENSE_PATH`.
