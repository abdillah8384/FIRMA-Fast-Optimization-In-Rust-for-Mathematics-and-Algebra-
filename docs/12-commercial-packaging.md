# 12 — Packaging & Migration from FIRMA v0.3.x

## 1. Distribution
FIRMA v0.4.x is distributed under the **MIT License** as one edition with every feature included:

| Artifact | Contents |
|---|---|
| `FIRMA-Studio-0.4.1-windows-x64-setup.exe` / `.msi` | FIRMA Studio desktop IDE with the bundled open-source solvers |
| `FIRMA-0.4.1-windows-x64.zip` | Portable `firmac.exe` CLI with `solvers/bin`, docs and examples |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying the downloads |
| Source code | This repository; build with `cargo build --release` or `build_release.ps1` |

Commercial solvers (Gurobi, CPLEX, MOSEK, Xpress, COPT, KNITRO, CONOPT, BARON) are loaded as plugins when installed and need their own vendor licenses.

## 2. Migration from FIRMA v0.3.x
1. Existing `.frm` models run **unchanged** under `firmac run model.frm`.
2. To use the v0.4 capabilities, add `@hard`/`@soft` annotations and an `agent { ... }` block where needed.
