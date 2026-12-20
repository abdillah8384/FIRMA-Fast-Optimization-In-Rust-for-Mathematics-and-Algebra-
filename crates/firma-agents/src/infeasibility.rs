//! Automated IIS Infeasibility Diagnosis & Bounded `@soft`-Only Elastic Repair Agent.
//!
//! Strictly enforces `docs/agents/00-project-rules.md` Rule #3:
//! Constraints marked `@hard` or listed in `guardrail.forbid_relax` are NEVER relaxed.

use serde::{Deserialize, Serialize};

use crate::protocol::GuardrailPolicy;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConstraintTag {
    Hard,
    Soft { penalty_weight: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct IisConflict {
    pub constraint_name: String,
    pub tag: ConstraintTag,
    pub nominal_rhs: f64,
    pub observed_violation: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ElasticRelaxationAction {
    pub constraint_name: String,
    pub slack_var_name: String,
    pub max_allowed_slack: f64,
    pub penalty_weight: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RepairPlan {
    pub auto_repair_allowed: bool,
    pub escalates_to_hitl: bool,
    pub hard_conflicts: Vec<String>,
    pub actions: Vec<ElasticRelaxationAction>,
    pub explanation: String,
}

/// Evaluates an IIS conflict set against `@hard` locks and `GuardrailPolicy`,
/// returning either a safe bounded elastic relaxation plan or a mandatory HITL escalation.
pub fn diagnose_and_plan_repair(
    conflicts: &[IisConflict],
    priority_order: &[String],
    guardrail: &GuardrailPolicy,
) -> RepairPlan {
    let mut hard_conflicts = Vec::new();
    let mut actions = Vec::new();

    let relax_frac_valid = guardrail.max_relax_fraction.is_finite()
        && guardrail.max_relax_fraction >= 0.0
        && guardrail.max_relax_fraction <= 1.0;

    for c in conflicts {
        let forbidden = guardrail
            .forbid_relax
            .iter()
            .any(|f| f.eq_ignore_ascii_case(&c.constraint_name));

        match c.tag {
            ConstraintTag::Hard => {
                hard_conflicts.push(c.constraint_name.clone());
            }
            ConstraintTag::Soft { penalty_weight }
                if !forbidden && relax_frac_valid && c.nominal_rhs.is_finite() && penalty_weight > 0 =>
            {
                let raw_slack = c.nominal_rhs.abs() * guardrail.max_relax_fraction;
                if !raw_slack.is_finite() {
                    hard_conflicts.push(c.constraint_name.clone());
                    continue;
                }
                let max_slack = raw_slack.max(1e-6);
                actions.push(ElasticRelaxationAction {
                    constraint_name: c.constraint_name.clone(),
                    slack_var_name: format!("__slack_{}", c.constraint_name.to_lowercase()),
                    max_allowed_slack: max_slack,
                    penalty_weight,
                });
            }
            ConstraintTag::Soft { .. } => {
                hard_conflicts.push(c.constraint_name.clone());
            }
        }
    }

    // Sort relaxations according to user-declared priority list
    actions.sort_by_key(|a| {
        priority_order
            .iter()
            .position(|p| p.eq_ignore_ascii_case(&a.constraint_name))
            .unwrap_or(usize::MAX)
    });

    if actions.is_empty() {
        RepairPlan {
            auto_repair_allowed: false,
            escalates_to_hitl: true,
            hard_conflicts: hard_conflicts.clone(),
            actions,
            explanation: format!(
                "ESCALATED_HITL: IIS involves only @hard or guardrail-locked constraints ({:?}). Automatic relaxation is strictly prohibited.",
                hard_conflicts
            ),
        }
    } else {
        RepairPlan {
            auto_repair_allowed: true,
            escalates_to_hitl: false,
            hard_conflicts,
            explanation: format!(
                "Prepared {} bounded @soft elastic relaxation(s) within max_relax={:.1}%.",
                actions.len(),
                guardrail.max_relax_fraction * 100.0
            ),
            actions,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_to_relax_hard_constraints() {
        let conflicts = vec![IisConflict {
            constraint_name: "PowerBalance".into(),
            tag: ConstraintTag::Hard,
            nominal_rhs: 400.0,
            observed_violation: 12.0,
        }];
        let plan = diagnose_and_plan_repair(&conflicts, &[], &GuardrailPolicy::default());
        assert!(!plan.auto_repair_allowed);
        assert!(plan.escalates_to_hitl);
        assert_eq!(plan.hard_conflicts, vec!["PowerBalance"]);
    }

    #[test]
    fn relaxes_soft_constraints_in_priority_order() {
        let conflicts = vec![
            IisConflict {
                constraint_name: "ReserveMargin".into(),
                tag: ConstraintTag::Soft { penalty_weight: 500 },
                nominal_rhs: 50.0,
                observed_violation: 2.0,
            },
            IisConflict {
                constraint_name: "RampUp".into(),
                tag: ConstraintTag::Soft { penalty_weight: 200 },
                nominal_rhs: 80.0,
                observed_violation: 3.0,
            },
        ];
        let plan = diagnose_and_plan_repair(
            &conflicts,
            &["RampUp".into(), "ReserveMargin".into()],
            &GuardrailPolicy::default(),
        );
        assert!(plan.auto_repair_allowed);
        assert_eq!(plan.actions[0].constraint_name, "RampUp");
        assert_eq!(plan.actions[1].constraint_name, "ReserveMargin");
    }

    #[test]
    fn refuses_non_finite_rhs_or_invalid_relax_fraction() {
        let conflicts = vec![IisConflict {
            constraint_name: "SoftBad".into(),
            tag: ConstraintTag::Soft { penalty_weight: 100 },
            nominal_rhs: f64::NAN,
            observed_violation: 1.0,
        }];
        let plan = diagnose_and_plan_repair(&conflicts, &[], &GuardrailPolicy::default());
        assert!(!plan.auto_repair_allowed);
        assert!(plan.escalates_to_hitl);
        assert_eq!(plan.hard_conflicts, vec!["SoftBad"]);
    }
}
