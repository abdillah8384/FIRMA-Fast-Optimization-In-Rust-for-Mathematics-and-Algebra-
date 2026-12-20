# 14 — Disaster Recovery Plan (DRP) & Business Continuity

## 1. Recovery Objectives
- **RTO (Recovery Time Objective):** $< 15\text{ minutes}$ for Enterprise REST/Digital Twin cluster; $< 2\text{ minutes}$ for stateless solver workers.
- **RPO (Recovery Point Objective):** $< 1\text{ minute}$ for versioned model repository, project memory ledger, and Blackboard audit logs.

## 2. Deterministic Replay & Failover
Because FIRMA v0.4.0 records every model SHA-256 hash, parameter snapshot, solver seed, and Blackboard agent transition:
1. **Stateless Compute Failover:** Active-passive or active-active Kubernetes/VM clusters can re-execute any in-flight optimization job deterministically from the persisted Blackboard snapshot.
2. **Air-Gapped Cold Standby:** Maintain a verified offline bundle containing:
   - Signed `FIRMAc` & `FIRMA-studio` binaries + `solvers/bin` shared libraries
   - Backup signed `FIRMA.lic` disaster-recovery floating key
   - Encrypted snapshots of `ProjectMemory` ledger and versioned `.frm` models
3. **LLM Outage Graceful Degradation:** If an external LLM provider becomes unreachable, `firma-agents` automatically falls back to **Deterministic Offline Mode** (heuristic solver routing + exact Rust IIS relaxation + structured template executive reporting) so mission-critical plant optimization **never halts**.

## 3. Quarterly DR Drill Checklist
- Restore versioned `.frm` repository + `ProjectMemory` from encrypted backup into isolated staging.
- Execute canonical validation suite (`LP`, `MILP`, `SOCP`, `SDP`, `NLP`, `Stochastic`, `Bilevel`, `Agentic IIS Repair`).
- Verify zero-hallucination QA certificates match golden baseline hashes.
