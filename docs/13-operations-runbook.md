# 13 — Production Operations Runbook

## 1. Service Health & SLO Targets
- **API Availability:** $\ge 99.95\%$ (Enterprise HA deployment)
- **Compiler P99 Latency (10k-var LP/MILP):** $< 40\text{ ms}$
- **QA Verification Gate Bypass Rate:** **0%** (hard invariant)
- **Digital Twin Control-Loop Deadline:** Configurable per twin (typically $100\text{ ms} - 5\text{ s}$)

## 2. Standard Operating Procedures (SOPs)
1. **Health Verification:** `GET /api/v1/health` must return `status: "ok"` and `solvers_ready >= 4`.
2. **Solver Plugin Failure:** Run `FIRMAc probe-plugin <vendor> <path>` to verify ABI compatibility and vendor license environment variables (`GRB_LICENSE_FILE`, `MOSEKLM_LICENSE_FILE`).
3. **Infeasibility Spike Alert:** Inspect `GET /api/v1/agents/trace/{run_id}` for IIS conflict clusters and verify SCADA telemetry denoising parameters (`HampelKalman` sigma threshold).
4. **Memory Pressure on Massive NLPs:** Set `FIRMA_BLOCK_SIZE=20000` and `FIRMA_THREADS=<physical_cores>` to cap peak RSS during block decomposition.
