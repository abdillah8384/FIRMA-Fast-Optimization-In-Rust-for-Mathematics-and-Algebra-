# 06 — Closed-Loop Digital Twin, Signal Denoising & Robust/DRO Recourse

## 1. Industrial Closed-Loop Architecture
FIRMA v0.4.0 upgrades FIRMA v0.3.1's `firma-uncertainty`, `firma-data`, and `firma-engine` Digital Twin hub with **Agentic Auto-Recourse**:

1. **Sense (`firma-data`):** Out-of-core $O(1)$-memory streaming ingestion of CSV/TSV/NDJSON/SCADA telemetry with Welford online mean/variance tracking.
2. **Denoise (`firma-uncertainty`):** Real-time outlier rejection and smoothing via `Hampel`, `EWMA`, `KalmanFilter1D`, `MovingMedian`, `SavitzkyGolay`, and hybrid `HampelKalman`.
3. **Protect (Robust / DRO):** Automatic reformulation into:
   - **Box** (Soyster)
   - **Budgeted** (Bertsimas–Sim $\Gamma$, preserves LP/MILP)
   - **Ellipsoidal** (Ben-Tal–Nemirovski $\Omega$, exact SOCP via `Clarabel`/`MOSEK`/`Gurobi`)
   - **Chance-Constrained Gaussian** & **Wasserstein/Cantelli DRO** ($\varepsilon$-risk SOCP)
4. **Optimize & Repair (`firma-agents` + `firma-fosi`):** If a sudden sensor spike causes temporary infeasibility, the **Debug Agent** activates bounded elastic recourse on `@soft` constraints (never `@hard` physical safety limits), solves within the control-loop SLA, and logs an alert.
5. **Clamp & Actuate:** Output setpoints pass through hard physical safety clamps before webhook/OPC-UA dispatch.

---

## 2. Example: Agentic Digital Twin Telemetry Cycle
```powershell
FIRMAc twin-sim examples/01_agentic_unit_commitment.frm `
  --param demand_peak --nominal 410 --noise 18.5 --steps 24 `
  --robust budgeted --gamma 2.0 --agent-repair
```
Every step outputs denoised telemetry, selected solver, primal/dual residual certificate, any `@soft` recourse slack used, and executive anomaly notes.
