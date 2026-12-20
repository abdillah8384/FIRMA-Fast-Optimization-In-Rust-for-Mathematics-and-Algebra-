# 04 — FOSI 27-Solver Ecosystem & Meta-Solver Router

## 1. Unified Solver Registry (FIRMA v0.4.0)

**FIRMA v0.4.0** extends the **FIRMA Open Solver Interface (FOSI)** to **27 integrated solver backends** spanning compiled-in Rust engines, in-process C-APIs, world-leading free/open-source solvers, GPU-accelerated solvers, and commercial plugins:

| Tier | Integration Mechanism | Solvers | License | Supported Classes |
|---|---|---|---|---|
| **1. Native Rust (Compiled-In)** | Zero-copy Rust structs, no external DLLs | `RAHPR_LP`, `RAHPR_MILP`, `Clarabel`, `FIRMA_Native` | Built-in | LP, MILP, QP, SOCP, SDP |
| **2. In-Process C-API** | Dynamic `libloading` (`solvers/bin`) | `HiGHS 1.13.1`, `Ipopt 3.14.19` (MUMPS + OpenBLAS) | MIT / EPL-2.0 | LP, MILP, QP, NLP, SOCP |
| **3. Free / Open-Source MP Drivers** | Universal MP driver protocol (`PATH` or `FIRMA_SOLVER_DIR`) | `SCIP`, `CBC`, `Clp`, `SYMPHONY`, `GLPK`, `Bonmin`, `Couenne`, `SHOT`, `SCS`, `OSQP` | Apache-2.0 / EPL-2.0 / MIT / GPL | LP, MILP, QP, MIQP, SOCP, SDP, NLP, Convex & Global MINLP |
| **4. GPU-Accelerated Open-Source** | REST / CUDA binary (`FIRMA_CUOPT_URL`, `PATH`) | `NVIDIA cuOpt`, `cuPDLP / cuPDLPx`, `MadNLP` | Apache-2.0 / MIT | Massive LP, MILP (beta), QP/SOCP (beta), VRP, Large-Scale NLP |
| **5. Commercial Plugins** | Dynamic `libloading` / MP driver (customer license) | `Gurobi`, `CPLEX`, `Xpress`, `COPT`, `MOSEK`, `KNITRO`, `CONOPT`, `BARON` | Commercial | LP, MILP, QP, MIQP, SOCP, MISOCP, SDP, NLP, Global MINLP |

Additionally, the **Outer-Approximation Bridge** (`crates/firma-fosi/src/bridge.rs`) converts `SOCP` / `MISOCP` problems into iterative polyhedral `LP` / `MILP` tangent cuts when conic solvers are unavailable.

---

## 2. World-Leading Free / Open-Source & GPU Solvers Spotlight

| Solver | Category | Key Strengths | License |
|---|---|---|---|
| **Bonmin** | Convex MINLP | Combines Ipopt IPM with branch-and-bound / outer-approximation for mixed-integer nonlinear models. | EPL-2.0 |
| **Couenne** | Global Nonconvex MINLP | Spatial branch-and-bound with convex under/over-estimators to guarantee global optimality on nonconvex terms (bilinear, trig, polynomials). | EPL-2.0 |
| **SCIP** | MILP / MIQP / MINLP | World-leading non-commercial constraint integer programming & spatial B&B solver. | Apache-2.0 |
| **SHOT** | Convex / Nonconvex MINLP | Extended supporting hyperplane algorithm, strong on large-scale convex MINLPs. | EPL-2.0 |
| **HiGHS** | LP / MILP / QP | Best-in-class open-source simplex, IPM, MIP, and QP solver called in-process via C API. | MIT |
| **Ipopt** | Smooth NLP | Leading open-source interior-point NLP solver paired with FIRMA's SoA batched AD derivatives. | EPL-2.0 |
| **CBC / Clp / SYMPHONY** | LP / MILP | Proven COIN-OR suite: `Clp` (fast LP simplex/barrier), `CBC` (branch-and-cut MILP), `SYMPHONY` (parallel MILP). | EPL-2.0 |
| **GLPK** | LP / MILP | Lightweight GNU Linear Programming Kit simplex & MIP solver. | GPL |
| **SCS** | Conic (LP/SOCP/SDP) | ADMM operator-splitting conic solver scaling smoothly to large sparse cones. | MIT |
| **OSQP** | Convex QP | Fast ADMM QP solver with division-free iterations and embeddable C footprint. | Apache-2.0 |
| **NVIDIA cuOpt** | GPU LP/MILP/QP/SOCP/VRP | Open-source GPU-accelerated engine excelling on million-variable LPs, primal MILP heuristics, and vehicle routing. | Apache-2.0 |
| **cuPDLP / cuPDLPx** | GPU LP | CUDA-accelerated Primal-Dual Hybrid Gradient (PDHG) solver for massive sparse LPs. | MIT |
| **MadNLP** | GPU / HPC NLP | Interior-point NLP solver designed for GPU KKT factorizations (e.g., NVIDIA `cuDSS`), ideal for large AC-OPF. | MIT |

---

## 3. Meta-Solver Router (`firma_agents::solver_router`)

FIRMA v0.4.0 extracts a structural fingerprint from `firma-ir::CompiledModel` (`problem_class`, `n_vars`, `n_constraints`, `nnz`, `density`, `n_integer_vars`, `n_soc_cones`, `n_psd_cones`, `is_convex`, `decomposable_blocks`) and ranks available backends automatically:

1. **Massive Sparse LP ($n \ge 100{,}000$, $\rho < 0.005$):** Prefers `NVIDIA cuOpt` (score 98), `cuPDLP` / `cuPDLPx` (97), `Gurobi` (96), `RAHPR_LP` (95), falling back to `HiGHS`, `Clp`, `Clarabel`, `FIRMA_Native`.
2. **MILP / MIQP:** Prefers `Gurobi` / `CPLEX` / `COPT` if licensed; otherwise `HiGHS` (90), `cuOpt` (88), `RAHPR_MILP` (84), `SCIP` (82), `SYMPHONY` (79), `CBC` (77), `FIRMA_Native` (70).
3. **QP:** Prefers `Gurobi` (97), `Clarabel` (92), `HiGHS` (89), `OSQP` (87), `Ipopt` (85).
4. **SOCP / SDP:** Prefers `MOSEK` (98), `Clarabel` (94), `Gurobi` (90, SOCP only), `SCS` (86), `Ipopt` (82, SOCP only).
5. **Large-Scale Smooth NLP:** Prefers `KNITRO` (97), `MadNLP` (95 GPU/HPC), `Ipopt` (94 in-process C-API + FIRMA AD), `CONOPT` (91).
6. **Global & Convex MINLP:** Prefers `BARON` (97), `SCIP` (92), `Couenne` (90 global nonconvex), `SHOT` (89), `Bonmin` (85 convex MINLP).
