# 09 — HPC & Cloud Cluster Execution

## 1. Multi-Core & Multi-Node Optimization
FIRMA v0.4.0 scales seamlessly from a laptop to supercomputing clusters:
- **In-Node Parallelism:** Rayon thread-pool execution (`FIRMA_THREADS`) for SoA batched automatic differentiation, `RAHPR_LP` PDHG matrix-vector products, connected-component block decomposition, and Hypercube scenario sweeps.
- **Cluster Orchestration (`FIRMAc hpc-manifest`):** Generates production job manifests for:
  - **Slurm** (`sbatch` array jobs with NUMA pinning)
  - **PBS / Torque** (`qsub` scripts)
  - **Kubernetes** (`Job` / `IndexedJob` YAML with resource limits & horizontal agent workers)
- **GPU Offloading:** Native REST/gRPC dispatch to **NVIDIA cuOpt** (`FIRMA_CUOPT_URL`) for massive LP/MILP/routing workloads.

## 2. Distributed Agentic Sweeps
When running 1,000+ stochastic or stress-test scenarios across a cluster, the **Orchestrator** shards scenarios across worker pods, aggregates primal/dual distributions, and tasks the **Reporter Agent** with producing a unified risk-frontier summary (Expected Cost vs. $\text{CVaR}_{0.95}$).
