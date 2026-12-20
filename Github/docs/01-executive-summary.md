# 01 — Executive Summary & Commercial Rebrand

## 1. Strategic Evolution: Academic Breakthrough to Commercial Category Leader

**FIRMA v0.1–v0.3.1** proved in peer-reviewed computational benchmarks (*Mathematical Programming Computation*) that a compiled Rust algebraic modeling language with Structure-of-Arrays (SoA) batched automatic differentiation, connected-component decomposition, and direct C-API solver bindings can match or outperform legacy modeling systems (GAMS, AMPL) and JIT-hosted DSLs (Julia/JuMP) by **10×–50×** in model generation time—with zero interpreter overhead.

However, enterprise operations research teams face three bottlenecks that pure modeling languages alone do not solve:
1. **The Modeling Talent Bottleneck:** Translating messy operational requirements into bug-free MILP, SOCP, SDP, Stochastic, or Bilevel formulations takes weeks of scarce PhD-level OR expertise.
2. **The Infeasibility & Solver-Tuning Bottleneck:** Production models fail silently on dirty SCADA/ERP data; diagnosing an Irreducible Inconsistent Subsystem (IIS) and selecting the right solver + tolerances among 20 backends requires deep specialist intuition.
3. **The Executive Trust Bottleneck:** Plant operators and CFOs do not trust "black-box" numbers or unverified LLM outputs; they require **mathematically verified decisions** paired with clear shadow-price explanations.

**FIRMA v0.4.0 (FIRMA® Enterprise Edition)** solves all three by fusing FIRMA's sub-millisecond Rust compiler with a **deterministic, zero-hallucination Multi-Agent AI Runtime**.

---

## 2. Commercial Identity

- **Product Name:** **FIRMA** (*Verified Enterprise Computation, Telemetry & Reasoning Architecture — Developed by FIRMA®*)
- **Heritage Line:** Powered by the **FIRMA v0.4** open-source (MIT) Rust Core
- **License Model:** Closed-Source Commercial License (Pro Workstation, Enterprise Floating, HPC/Cloud Cluster, OEM Embedded). Open-access distribution ended at FIRMA v0.3.1 (MIT).
- **Primary File Extension:** `.frm` (FIRMA Model — full superset of `.frm` v0.3.1 syntax)
- **Primary CLI:** `FIRMAc` (backward-compatible symlink/alias `firmac`)

---

## 3. Core Commercial Differentiators

| Capability | Legacy AMLs (GAMS / AMPL / AIMMS) | Scripting DSLs (JuMP / Pyomo / MATLAB) | **FIRMA v0.4.0** |
|---|---|---|---|
| **Compilation Speed** | Fast C/C++ | Slow JIT (Julia) or Python/MATLAB interpreter bottleneck | **Native Rust AOT + SoA Batched AD (sub-ms)** |
| **Embedded Multi-Agent AI** | External bolt-on MCP only | None native | **11-Agent Verified Runtime compiled into the engine** |
| **Hallucination Prevention** | N/A | N/A | **Mandatory compiler + KKT/primal-dual verification gate** |
| **Advanced Math Syntax** | Separate EMP/extensions | Manual reformulation or external packages | **Native `stage`/`CVaR`, `follower` (KKT), `norm2` (SOCP), `>=_psd` (SDP), `robust`** |
| **Closed-Loop Digital Twin** | Separate paid server add-ons | Manual glue code | **Built-in Hampel+Kalman denoising + safety clamp + REST/MCP** |
| **Embedded Pure-Rust Solvers** | Requires external solvers | Requires external solvers | **20 FOSI solvers incl. embedded `RAHPR_LP`, `RAHPR_MILP`, `Clarabel`** |
