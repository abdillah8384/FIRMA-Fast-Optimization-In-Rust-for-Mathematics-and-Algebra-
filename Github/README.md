# FIRMA v0.4.1
### **F**ast **O**ptimization **i**n **R**ust for **M**athematics and **A**lgebra

> **Public GitHub Release — Built on FIRMA Core**  
> **Founder & Principal Architect:** Muhammad Abdillah — Electrical Engineering Study Program, Universitas Pertamina  
> **License:** See [LICENSE-COMMERCIAL.md](LICENSE-COMMERCIAL.md)  
> **Version:** `0.4.1` | **Windows Product & Installer:** `FIRMA` / `FIRMA Studio` (`id.ac.universitaspertamina.firma`)

---

## 1. Unified Identity in v0.4.0

Starting with **v0.4.0**, the software uses a single, clean identity everywhere on Windows (identifiers, installer, Start Menu, CLI binary, and Studio desktop app):

- **Product Name:** **FIRMA** / **FIRMA Studio v0.4.1**
- **CLI Binary:** `firmac.exe`
- **Desktop GUI Binary:** `firma-studio.exe`
- **Windows App Identifier:** `id.ac.universitaspertamina.firma`
- **Installer & Portable Archives:** `FIRMA-Studio-0.4.1-windows-x64.msi`, `FIRMA-Studio-0.4.1-windows-x64-setup.exe`, `FIRMA-0.4.1-windows-x64.zip`
- **Model File Format:** `.frm` (backward-compatible across all FIRMA versions)
- **Security & Integrity:** Strict Tauri CSP, pure-Rust FIPS 180-4 SHA-256 verification, path/size input guards, and OS-native secret protection (Windows DPAPI). See [SECURITY.md](SECURITY.md).

---

## 2. What Makes FIRMA v0.4.1 Different

Compared to **Pyomo** (`pyomo.org`), **JuMP** (`jump.dev`), **AIMMS** (`aimms.com`), **AMPL** (`ampl.com`), **GAMS** (`gams.com`), and **PuLP** (`pypi.org/project/PuLP/`):

| Platform | Primary Differentiator vs FIRMA v0.4.1 |
|---|---|
| **Pyomo** (`pyomo.org`) | Pure-Python OOP modeling (`ConcreteModel`, `rule=` callbacks) with high memory/build overhead and external `.nl`/`.lp` serialization; FIRMA compiles AOT in Rust (`<5 ms` startup) with in-process C-API & native Rust solvers. |
| **JuMP** (`jump.dev`) | Julia macro DSL (`@variable`, `@constraint`) with 5–20 s LLVM JIT latency and fragmented packages for stochastic/bilevel/robust; FIRMA provides native single-pass syntax for LP, MILP, QP, SOCP, SDP, NLP, MINLP, Stochastic (`CVaR`), Bilevel (`follower`), and Robust/DRO out of the box. |
| **AIMMS** (`aimms.com`) | Proprietary attribute-tree GUI modeling (~3× more verbose) tied to heavy Windows/WebUI tooling; FIRMA offers clean textbook `.frm` syntax, native LaTeX/Unicode math, and lightweight ~10 MB deployment. |
| **AMPL** (`ampl.com`) | Model files (`.mod`/`.dat`) are written and checked outside the solver engine through external tooling and `amplpy`; FIRMA runs **compiler-in-the-loop** verification directly inside the Rust core (`firma-syntax → firma-ir → firma-fosi`) with deterministic `@hard`/`@soft` IIS repair guardrails. |
| **GAMS** (`gams.com`) | Requires two-pass `Equations` declarations, `=e=`/`=l=`/`=g=` operators, trailing `;`, and dollar conditionals `$(ord(t)>1)`; FIRMA uses single-pass declarations, chained bounds (`a <= x <= b`), unified `[i in I \| cond]` filters, and native Unicode (`Σ, ∈, ≤, ⪰`). |
| **PuLP** (`pypi.org/project/PuLP/`) | Lightweight Python LP/MILP-only library (no native NLP, MINLP, SOCP, SDP, stochastic, bilevel, or robust support); FIRMA spans all major optimization classes in a single compiled engine with exact batched automatic differentiation. |

See the full side-by-side comparison and code examples in [docs/02-syntax-comparison.md](docs/02-syntax-comparison.md).

---

## 3. Unified 27-Solver FOSI Ecosystem (Free, Open-Source, GPU & Commercial)

FIRMA v0.4.1 routes models automatically across **27 integrated FOSI backends**:

- **Native Rust (Compiled-In, Zero External DLLs):** `RAHPR_LP`, `RAHPR_MILP`, `Clarabel`, `FIRMA_Native`
- **In-Process Open-Source C-API (`solvers/bin`):** `HiGHS 1.13.1`, `Ipopt 3.14.19` (MUMPS + OpenBLAS)
- **World-Leading Free / Open-Source MP Drivers:**
  - **MILP / LP:** `SCIP`, `CBC`, `Clp`, `SYMPHONY`, `GLPK`
  - **MINLP (Convex & Global Nonconvex):** `Bonmin` (convex MINLP, EPL-2.0), `Couenne` (global nonconvex MINLP spatial B&B, EPL-2.0), `SHOT` (supporting hyperplane MINLP, EPL-2.0)
  - **Conic & QP First-Order:** `SCS` (LP/QP/SOCP/SDP, MIT), `OSQP` (ADMM QP, Apache-2.0)
- **GPU-Accelerated Open-Source Solvers:**
  - **`NVIDIA cuOpt`** (Open-Source **Apache-2.0** GPU LP/MILP/QP/SOCP/VRP via `FIRMA_CUOPT_URL`)
  - **`cuPDLP` / `cuPDLPx`** (Open-Source **MIT** CUDA GPU-accelerated PDHG for massive sparse LPs)
  - **`MadNLP`** (Open-Source **MIT** GPU/HPC interior-point NLP via NVIDIA `cuDSS`)
- **Commercial C-API / MP Plugins (Customer License):** `Gurobi`, `CPLEX`, `Xpress`, `COPT`, `MOSEK`, `KNITRO`, `CONOPT`, `BARON`

See [docs/04-solver-ecosystem.md](docs/04-solver-ecosystem.md) for the complete license, algorithm, and routing matrix.

---

## 4. Building Windows Release Artifacts (`.exe`, `.msi`, `.zip`)

```powershell
.\build_release.ps1
```
Produces:
- `dist\firmac.exe` (CLI)
- `dist\FIRMA-Studio-0.4.1-windows-x64.exe` (Desktop IDE)
- `dist\FIRMA-Studio-0.4.1-windows-x64.msi` (Windows Installer)
- `dist\FIRMA-Studio-0.4.1-windows-x64-setup.exe` (NSIS Installer)
- `dist\FIRMA-0.4.1-windows-x64.zip` (Portable bundle with SHA-256 checksums)
