//! Master Multi-Agent Optimization Orchestrator (`docs/agents/03-orchestrator.md`).
//!
//! Coordinates LicenseGuard -> Meta-Solver Router -> Solve -> IIS Debug/Repair ->
//! QA Verification Gate -> Executive Reporter over a shared `BlackboardState`.

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::infeasibility::{diagnose_and_plan_repair, IisConflict, RepairPlan};
use crate::licensing::{CommercialFeature, LicenseError, LicenseGuard};
use crate::protocol::{
    AgentRole, BlackboardState, GuardrailPolicy, ModelFingerprint, SolveTelemetry,
    VerificationCertificate,
};
use crate::solver_router::{route_solver, SolverRoutingDecision};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct OrchestratorConfig {
    pub max_compile_retries: usize,
    pub max_repair_iterations: usize,
    pub audience: String,
    pub repair_priority: Vec<String>,
}

impl Default for OrchestratorConfig {
    fn default() -> Self {
        Self {
            max_compile_retries: 4,
            max_repair_iterations: 3,
            audience: "executive".into(),
            repair_priority: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrchestratorStatus {
    VerifiedOptimal,
    RepairPlanned,
    EscalatedHitl,
    QaRejected,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct OrchestratorOutcome {
    pub status: OrchestratorStatus,
    pub routing: SolverRoutingDecision,
    pub certificate: Option<VerificationCertificate>,
    pub repair_plan: Option<RepairPlan>,
    pub executive_report: String,
    pub blackboard: BlackboardState,
}

pub struct AgentOrchestrator {
    config: OrchestratorConfig,
}

impl AgentOrchestrator {
    pub fn new(config: OrchestratorConfig) -> Self {
        Self { config }
    }

    /// Executes the verified post-compilation multi-agent pipeline:
    /// 1. SecurityAgent license check
    /// 2. Meta-Solver Router selection across FOSI solvers
    /// 3. QaAgent primal/dual/integrality verification OR DebugAgent IIS repair
    /// 4. ReporterAgent grounded executive brief
    pub fn evaluate_run(
        &self,
        run_id: impl Into<String>,
        license: &LicenseGuard,
        fingerprint: &ModelFingerprint,
        available_solvers: &[String],
        telemetry: &SolveTelemetry,
        iis_conflicts: &[IisConflict],
        guardrail: GuardrailPolicy,
    ) -> Result<OrchestratorOutcome, LicenseError> {
        license.require_feature(CommercialFeature::AgentRuntime)?;

        let mut bb = BlackboardState::new(run_id, guardrail.clone());
        bb.post(
            AgentRole::SecurityAgent,
            AgentRole::Orchestrator,
            "license_verified",
            json!({ "customer": license.customer(), "tier": license.tier() }),
        );

        let routing = route_solver(fingerprint, available_solvers);
        bb.post(
            AgentRole::BackendAgent,
            AgentRole::Orchestrator,
            "solver_routed",
            serde_json::to_value(&routing).unwrap_or_default(),
        );

        // Handle infeasibility via DebugAgent
        if telemetry.status.eq_ignore_ascii_case("Infeasible") {
            let plan = diagnose_and_plan_repair(iis_conflicts, &self.config.repair_priority, &guardrail);
            bb.post(
                AgentRole::DebugAgent,
                AgentRole::Orchestrator,
                "iis_diagnosis",
                serde_json::to_value(&plan).unwrap_or_default(),
            );
            let status = if plan.escalates_to_hitl {
                OrchestratorStatus::EscalatedHitl
            } else {
                OrchestratorStatus::RepairPlanned
            };
            let report = format!(
                "[FIRMA Reporter | {}] Model '{}' returned INFEASIBLE via {}. {}",
                self.config.audience, fingerprint.model_name, telemetry.solver_id, plan.explanation
            );
            bb.executive_report = Some(report.clone());
            return Ok(OrchestratorOutcome {
                status,
                routing,
                certificate: None,
                repair_plan: Some(plan),
                executive_report: report,
                blackboard: bb,
            });
        }

        // QA Agent Mathematical Verification Gate (fail-closed on NaN, Inf, or negative values)
        let mut notes = Vec::new();
        let status_ok = telemetry.status.eq_ignore_ascii_case("Optimal");
        let tol_valid = guardrail.primal_tol.is_finite()
            && guardrail.primal_tol >= 0.0
            && guardrail.dual_tol.is_finite()
            && guardrail.dual_tol >= 0.0
            && guardrail.mip_gap.is_finite()
            && guardrail.mip_gap >= 0.0;
        let obj_ok = matches!(telemetry.objective, Some(v) if v.is_finite());
        let time_ok = telemetry.solve_ms.is_finite() && telemetry.solve_ms >= 0.0;
        let primal_ok = telemetry.primal_residual.is_finite()
            && telemetry.primal_residual >= 0.0
            && guardrail.primal_tol.is_finite()
            && guardrail.primal_tol >= 0.0
            && telemetry.primal_residual <= guardrail.primal_tol;
        let dual_ok = telemetry.dual_residual.is_finite()
            && telemetry.dual_residual >= 0.0
            && guardrail.dual_tol.is_finite()
            && guardrail.dual_tol >= 0.0
            && telemetry.dual_residual <= guardrail.dual_tol;
        let int_ok = telemetry.integrality_violation.is_finite()
            && telemetry.integrality_violation >= 0.0
            && telemetry.integrality_violation <= 1e-6;
        let gap_ok = telemetry.mip_gap.is_finite()
            && telemetry.mip_gap >= 0.0
            && guardrail.mip_gap.is_finite()
            && guardrail.mip_gap >= 0.0
            && telemetry.mip_gap <= guardrail.mip_gap;

        if !status_ok {
            notes.push(format!(
                "Solver status is '{}' (expected 'Optimal')",
                telemetry.status
            ));
        }
        if !tol_valid {
            notes.push("Guardrail tolerances must be finite and non-negative".into());
        }
        if !obj_ok {
            notes.push("Objective value is missing or non-finite (NaN/Inf)".into());
        }
        if !time_ok {
            notes.push("Solve time telemetry must be finite and non-negative".into());
        }
        if !primal_ok {
            notes.push(format!(
                "Primal residual {:.2e} is invalid or exceeds tolerance {:.2e}",
                telemetry.primal_residual, guardrail.primal_tol
            ));
        }
        if !dual_ok {
            notes.push(format!(
                "Dual residual {:.2e} is invalid or exceeds tolerance {:.2e}",
                telemetry.dual_residual, guardrail.dual_tol
            ));
        }
        if !int_ok {
            notes.push(format!(
                "Integrality violation {:.2e} is invalid or exceeds 1e-6",
                telemetry.integrality_violation
            ));
        }
        if !gap_ok {
            notes.push(format!(
                "MIP gap {:.2e} is invalid or exceeds tolerance {:.2e}",
                telemetry.mip_gap, guardrail.mip_gap
            ));
        }

        let verified = status_ok && tol_valid && obj_ok && time_ok && primal_ok && dual_ok && int_ok && gap_ok;
        let cert = VerificationCertificate {
            verified,
            solver_used: telemetry.solver_id.clone(),
            primal_residual: telemetry.primal_residual,
            dual_residual: telemetry.dual_residual,
            integrality_violation: telemetry.integrality_violation,
            mip_gap: telemetry.mip_gap,
            notes,
        };
        bb.certificate = Some(cert.clone());
        bb.post(
            AgentRole::QaAgent,
            AgentRole::ReporterAgent,
            "verification_certificate",
            serde_json::to_value(&cert).unwrap_or_default(),
        );

        let (status, report) = if verified {
            let obj = telemetry.objective.unwrap_or_default();
            (
                OrchestratorStatus::VerifiedOptimal,
                format!(
                    "[FIRMA Verified Executive Brief | {}] Model '{}' ({}, {} vars, {} constraints) solved to VERIFIED OPTIMALITY by {} in {:.2} ms. Verified Objective = {:.6}. Primal residual = {:.2e}, MIP gap = {:.2e}. Zero-hallucination gate: PASSED.",
                    self.config.audience,
                    fingerprint.model_name,
                    fingerprint.problem_class.as_str(),
                    fingerprint.n_vars,
                    fingerprint.n_constraints,
                    telemetry.solver_id,
                    telemetry.solve_ms,
                    obj,
                    telemetry.primal_residual,
                    telemetry.mip_gap
                ),
            )
        } else {
            (
                OrchestratorStatus::QaRejected,
                format!(
                    "[FIRMA QA Gate REJECTED] Model '{}' failed mathematical verification: {:?}",
                    fingerprint.model_name, cert.notes
                ),
            )
        };

        bb.executive_report = Some(report.clone());
        Ok(OrchestratorOutcome {
            status,
            routing,
            certificate: Some(cert),
            repair_plan: None,
            executive_report: report,
            blackboard: bb,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::licensing::{LicenseCertificate, LicenseTier};
    use crate::protocol::ProblemClass;

    #[test]
    fn verifies_optimal_solution_and_produces_grounded_report() {
        let cert = LicenseCertificate {
            license_id: "FIRMA-PRO-001".into(),
            customer: "STEM Institute".into(),
            tier: LicenseTier::Pro,
            max_seats: 1,
            max_cores: 16,
            expires_epoch: 2_000_000_000,
            ed25519_signature_hex: "b".repeat(128),
        };
        let guard = LicenseGuard::verify(cert, 1_700_000_000).unwrap();
        let fp = ModelFingerprint {
            model_name: "UnitCommitment".into(),
            problem_class: ProblemClass::Milp,
            n_vars: 36,
            n_integer_vars: 18,
            n_constraints: 54,
            nnz: 140,
            n_soc_cones: 0,
            n_psd_cones: 0,
            is_convex: false,
            decomposable_blocks: 1,
        };
        let tel = SolveTelemetry {
            solver_id: "HiGHS".into(),
            status: "Optimal".into(),
            objective: Some(51420.0),
            primal_residual: 1e-10,
            dual_residual: 1e-10,
            integrality_violation: 0.0,
            mip_gap: 0.0,
            solve_ms: 4.2,
        };
        let orch = AgentOrchestrator::new(OrchestratorConfig::default());
        let out = orch
            .evaluate_run("run-1", &guard, &fp, &["HiGHS".into(), "RAHPR_MILP".into()], &tel, &[], GuardrailPolicy::default())
            .unwrap();
        assert!(matches!(out.status, OrchestratorStatus::VerifiedOptimal));
        assert!(out.certificate.unwrap().verified);
        assert!(out.executive_report.contains("VERIFIED OPTIMALITY"));
    }

    #[test]
    fn rejects_non_optimal_status_even_with_objective() {
        let cert = LicenseCertificate {
            license_id: "FIRMA-PRO-002".into(),
            customer: "STEM Institute".into(),
            tier: LicenseTier::Pro,
            max_seats: 1,
            max_cores: 16,
            expires_epoch: 2_000_000_000,
            ed25519_signature_hex: "c".repeat(128),
        };
        let guard = LicenseGuard::verify(cert, 1_700_000_000).unwrap();
        let fp = ModelFingerprint {
            model_name: "UnboundedTest".into(),
            problem_class: ProblemClass::Lp,
            n_vars: 10,
            n_integer_vars: 0,
            n_constraints: 5,
            nnz: 20,
            n_soc_cones: 0,
            n_psd_cones: 0,
            is_convex: true,
            decomposable_blocks: 1,
        };
        let tel = SolveTelemetry {
            solver_id: "HiGHS".into(),
            status: "Unbounded".into(),
            objective: Some(0.0),
            primal_residual: 0.0,
            dual_residual: 0.0,
            integrality_violation: 0.0,
            mip_gap: 0.0,
            solve_ms: 1.0,
        };
        let orch = AgentOrchestrator::new(OrchestratorConfig::default());
        let out = orch
            .evaluate_run("run-2", &guard, &fp, &["HiGHS".into()], &tel, &[], GuardrailPolicy::default())
            .unwrap();
        assert!(matches!(out.status, OrchestratorStatus::QaRejected));
        assert!(!out.certificate.unwrap().verified);
    }

    #[test]
    fn rejects_nan_objective_and_negative_residuals() {
        let cert = LicenseCertificate {
            license_id: "FIRMA-PRO-003".into(),
            customer: "STEM Institute".into(),
            tier: LicenseTier::Pro,
            max_seats: 1,
            max_cores: 16,
            expires_epoch: 2_000_000_000,
            ed25519_signature_hex: "d".repeat(128),
        };
        let guard = LicenseGuard::verify(cert, 1_700_000_000).unwrap();
        let fp = ModelFingerprint {
            model_name: "InvalidTelemetry".into(),
            problem_class: ProblemClass::Lp,
            n_vars: 10,
            n_integer_vars: 0,
            n_constraints: 5,
            nnz: 20,
            n_soc_cones: 0,
            n_psd_cones: 0,
            is_convex: true,
            decomposable_blocks: 1,
        };
        let tel = SolveTelemetry {
            solver_id: "HiGHS".into(),
            status: "Optimal".into(),
            objective: Some(f64::NAN),
            primal_residual: -1.0,
            dual_residual: 0.0,
            integrality_violation: 0.0,
            mip_gap: 0.0,
            solve_ms: 1.0,
        };
        let orch = AgentOrchestrator::new(OrchestratorConfig::default());
        let out = orch
            .evaluate_run("run-3", &guard, &fp, &["HiGHS".into()], &tel, &[], GuardrailPolicy::default())
            .unwrap();
        assert!(matches!(out.status, OrchestratorStatus::QaRejected));
        assert!(!out.certificate.unwrap().verified);
    }
}
