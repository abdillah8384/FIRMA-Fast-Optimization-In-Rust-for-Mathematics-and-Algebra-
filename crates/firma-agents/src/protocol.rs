//! Typed Inter-Agent Blackboard, Message Envelopes, Guardrails & Verification Certificates.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentRole {
    #[serde(rename = "coordinator", alias = "orchestrator")]
    Orchestrator,
    #[serde(rename = "planner", alias = "planner_agent")]
    PlannerAgent,
    #[serde(rename = "structure_analyzer", alias = "architect_agent")]
    ArchitectAgent,
    #[serde(rename = "execution_engine", alias = "backend_agent")]
    BackendAgent,
    #[serde(rename = "presentation", alias = "frontend_agent")]
    FrontendAgent,
    #[serde(rename = "qa_gate", alias = "qa_agent")]
    QaAgent,
    #[serde(rename = "conflict_diagnosis", alias = "debug_agent")]
    DebugAgent,
    #[serde(rename = "security_gate", alias = "security_agent")]
    SecurityAgent,
    #[serde(rename = "deployment", alias = "dev_ops_agent")]
    DevOpsAgent,
    #[serde(rename = "summary_output", alias = "reporter_agent")]
    ReporterAgent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ProblemClass {
    Lp,
    Milp,
    Qp,
    Miqp,
    Socp,
    Misocp,
    Sdp,
    Nlp,
    Minlp,
}

impl ProblemClass {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Lp => "LP",
            Self::Milp => "MILP",
            Self::Qp => "QP",
            Self::Miqp => "MIQP",
            Self::Socp => "SOCP",
            Self::Misocp => "MISOCP",
            Self::Sdp => "SDP",
            Self::Nlp => "NLP",
            Self::Minlp => "MINLP",
        }
    }
}

/// Structural fingerprint extracted from `firma-ir::CompiledModel` for Meta-Solver Routing.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ModelFingerprint {
    pub model_name: String,
    pub problem_class: ProblemClass,
    pub n_vars: usize,
    pub n_integer_vars: usize,
    pub n_constraints: usize,
    pub nnz: usize,
    pub n_soc_cones: usize,
    pub n_psd_cones: usize,
    pub is_convex: bool,
    pub decomposable_blocks: usize,
}

impl ModelFingerprint {
    pub fn density(&self) -> f64 {
        let denom = (self.n_vars as f64) * (self.n_constraints as f64);
        if !denom.is_finite() || denom <= 0.0 {
            0.0
        } else {
            ((self.nnz as f64) / denom).clamp(0.0, 1.0)
        }
    }
}

/// Guardrail policy parsed from `agent { guardrail: verify(...) }` in `.frm` models.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct GuardrailPolicy {
    pub primal_tol: f64,
    pub dual_tol: f64,
    pub mip_gap: f64,
    pub zero_hallucination: bool,
    pub max_relax_fraction: f64,
    pub forbid_relax: Vec<String>,
}

impl Default for GuardrailPolicy {
    fn default() -> Self {
        Self {
            primal_tol: 1e-6,
            dual_tol: 1e-6,
            mip_gap: 1e-4,
            zero_hallucination: true,
            max_relax_fraction: 0.05,
            forbid_relax: Vec::new(),
        }
    }
}

/// Signed mathematical verification certificate issued exclusively by `QaAgent`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct VerificationCertificate {
    pub verified: bool,
    pub solver_used: String,
    pub primal_residual: f64,
    pub dual_residual: f64,
    pub integrality_violation: f64,
    pub mip_gap: f64,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SolveTelemetry {
    pub solver_id: String,
    pub status: String,
    pub objective: Option<f64>,
    pub primal_residual: f64,
    pub dual_residual: f64,
    pub integrality_violation: f64,
    pub mip_gap: f64,
    pub solve_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AgentMessage {
    pub seq: u64,
    pub from: AgentRole,
    pub to: AgentRole,
    pub kind: String,
    pub payload: Value,
}

/// Shared Blackboard holding immutable audit trace for a single orchestration run.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct BlackboardState {
    pub run_id: String,
    pub guardrail: GuardrailPolicy,
    pub messages: Vec<AgentMessage>,
    pub repair_iterations: usize,
    pub compile_retries: usize,
    pub certificate: Option<VerificationCertificate>,
    pub executive_report: Option<String>,
}

impl BlackboardState {
    pub fn new(run_id: impl Into<String>, guardrail: GuardrailPolicy) -> Self {
        Self {
            run_id: run_id.into(),
            guardrail,
            messages: Vec::new(),
            repair_iterations: 0,
            compile_retries: 0,
            certificate: None,
            executive_report: None,
        }
    }

    pub fn post(&mut self, from: AgentRole, to: AgentRole, kind: impl Into<String>, payload: Value) {
        let seq = (self.messages.len() as u64) + 1;
        self.messages.push(AgentMessage {
            seq,
            from,
            to,
            kind: kind.into(),
            payload,
        });
    }
}
