//! FIRMA v0.5.0 — Embedded Multi-Agent Optimization Runtime & Harness² Engine
//!
//! **FIRMA** (*Fast Optimization in Rust for Mathematics and Algebra*)
//! Copyright © 2026 Muhammad Abdillah. Proprietary Commercial Software.
//!
//! This crate embeds the zero-hallucination, compiler-in-the-loop multi-agent
//! runtime directly inside the Rust optimization engine:
//! - `protocol`: Typed inter-agent Blackboard, messages, guardrails & certificates
//! - `licensing`: Commercial tier/feature enforcement & license certificate guard
//! - `solver_router`: Meta-Solver Router across all FOSI CPU, commercial, free open-source & GPU solvers
//! - `infeasibility`: Automated IIS isolation & `@soft`-only elastic repair
//! - `orchestrator`: Deterministic state-machine orchestrator (Plan → Verify → Solve → Repair → Report)
//! - `mcp_v4`: FIRMA MCP JSON-RPC 2.0 server (`firma-engine-mcp` v0.5.0)
//! - `harness2`: Embedded pure-Rust Harness² recursive agent harnessing engine (Propose–Probe–Compose + Experience Library)

pub mod harness2;
pub mod infeasibility;
pub mod licensing;
pub mod mcp_v4;
pub mod orchestrator;
pub mod protocol;
pub mod solver_router;

pub use infeasibility::{diagnose_and_plan_repair, ConstraintTag, IisConflict, RepairPlan};
pub use licensing::{CommercialFeature, LicenseCertificate, LicenseError, LicenseGuard, LicenseTier};
pub use mcp_v4::handle_mcp_v4_jsonrpc;
pub use orchestrator::{AgentOrchestrator, OrchestratorConfig, OrchestratorOutcome};
pub use protocol::{
    AgentMessage, AgentRole, BlackboardState, GuardrailPolicy, ModelFingerprint, ProblemClass,
    SolveTelemetry, VerificationCertificate,
};
pub use solver_router::{route_solver, SolverCandidate, SolverRoutingDecision};
pub use harness2::{
    plan_for, run_parallel, run_sequential, validate_tree, ExecutionPlan, ExperienceRecord,
    HarnessAdapter, HarnessTree, Ledger, Library, ModeResult, Proposer, ProposerReply,
    RecursionMode, RunView, SurfaceSpec, TreeCensus,
};
