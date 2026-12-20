# FIRMA v0.4.0 — Proprietary Commercial Software License

**Copyright © 2026 Muhammad Abdillah. All Rights Reserved.**  
**Product:** FIRMA (Verified Enterprise Computation, Telemetry & Reasoning Architecture) — Developed by FIRMA® (v0.4.0)

---

## 1. Notice of Commercial Transition

Prior academic versions of FIRMA (`v0.1.0` through `v0.3.1`) were released under the MIT License for reproducible research accompanying the *Mathematical Programming Computation* publication.

Starting with **v0.4.0 (`FIRMA — Developed by FIRMA®`)**, this software—including its embedded automated solver pipeline (`firma-agents` crate), commercial solver router, Ed25519 license manager, enterprise Digital Twin hub, HPC orchestration modules, FIRMA Studio IDE enhancements, and all associated documentation—is **PROPRIETARY AND CONFIDENTIAL COMMERCIAL SOFTWARE**. It is **NOT** open-access or open-source.

## 2. Grant of License (Subject to Executed Order Form)

Subject to payment of applicable license fees and a valid cryptographically signed license key (`FIRMA.lic`), Licensor grants Licensee a limited, non-exclusive, non-transferable, revocable license according to the purchased tier:

1. **FIRMA Pro (Single-Seat Node-Locked):** Installation on one (1) designated workstation for one (1) named user. Includes core compiler, FOSI open-source/native solvers, and the local automated solver pipeline.
2. **FIRMA Enterprise (Floating / Team Server):** Concurrent seats managed by an on-premise or private-cloud license server, full automated solver pipeline, commercial solver plugins (Gurobi/CPLEX/MOSEK/Xpress/KNITRO), Digital Twin Hub, and RBAC audit logs.
3. **FIRMA HPC & Cloud Cluster:** Multi-node Slurm/PBS/Kubernetes parallel Hypercube sweeps, distributed solver workers, and GPU (`NVIDIA cuOpt`) acceleration.
4. **FIRMA OEM / Embedded:** Right to embed `FIRMA-runtime` inside Licensee's commercial industrial products under a separate royalty/OEM agreement.
5. **Academic Evaluation (Restricted Non-Commercial):** Time-limited evaluation license granted exclusively to degree-granting universities for non-commercial teaching and research; commercial consulting or production deployment is strictly prohibited.

## 3. Restrictions

Licensee shall NOT:
- Reverse-engineer, decompile, disassemble, or bypass the Ed25519 license verification or feature-gating mechanisms.
- Redistribute, sublicense, rent, lease, or offer the software as a public SaaS/time-sharing service without an Enterprise SaaS or OEM addendum.
- Remove or alter any copyright, trademark (`FIRMA`, `FIRMA®`), or proprietary notices.
- Use the software's outputs or pipeline configurations to train competing commercial optimization compilers or modeling-language models.

## 4. Third-Party Solver Libraries

Bundled open-source solver binaries (e.g., HiGHS under MIT, Ipopt under EPL-2.0, MUMPS under CeCILL-C, OpenBLAS under BSD-3-Clause) remain governed by their respective third-party licenses as documented in `solvers/LICENSES`. Commercial third-party solvers (Gurobi, CPLEX, MOSEK, Xpress, COPT, KNITRO, CONOPT) require separate licenses from their respective vendors.

## 5. Contact & Commercial Licensing

For commercial licensing, OEM embedding, or enterprise support inquiries:  
**Muhammad Abdillah** — Founder & Principal Architect, FIRMA® Enterprise Optimization  
Electrical Engineering Study Program, Universitas Pertamina
