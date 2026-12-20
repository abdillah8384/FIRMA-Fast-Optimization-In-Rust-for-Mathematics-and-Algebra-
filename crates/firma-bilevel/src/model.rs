//! Canonical linear bilevel problem representation & MibS/BOBILib `.aux` parser.
//!
//! Adapted from Beers (https://github.com/thkleinert/Beers, MIT License).
//!
//! Internal canonical conventions (strict):
//! 1. Every follower constraint is stored as `<=`: `Cx + Dy <= b`.
//!    (`>=` rows are negated on ingest; `==` rows split into two `<=` rows.)
//! 2. The follower objective is stored in **maximize** convention.
//!    (`Minimize` objectives are negated on ingest.)
//! 3. Leader variable *boxes* may enter follower certificates; leader *coupling rows* may NOT.

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RowSense {
    Le,
    Ge,
    Eq,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjSense {
    Minimize,
    Maximize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BilevelMode {
    /// Continuous leader, continuous follower LP (exact KKT complementarity B&B).
    LpLp,
    /// Mixed-integer leader, continuous follower LP (leader-integrality-preserving).
    MipLp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct VariableSpec {
    pub name: String,
    pub lower: f64,
    pub upper: f64,
    pub is_integer: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LinearRow {
    pub name: String,
    /// Coefficients on leader variables `x` (length = `leader_vars.len()`).
    pub leader_coeffs: Vec<f64>,
    /// Coefficients on follower variables `y` (length = `follower_vars.len()`).
    pub follower_coeffs: Vec<f64>,
    /// Stored canonical right-hand side `b` (for follower rows, always `<=`).
    pub rhs: f64,
    pub is_follower_row: bool,
}

#[derive(Debug, Error)]
pub enum BilevelModelError {
    #[error("Non-finite value in '{field}'")]
    NonFinite { field: String },
    #[error("Inconsistent bounds for variable '{name}': lower={lower} > upper={upper}")]
    InconsistentBounds { name: String, lower: f64, upper: f64 },
    #[error("Coefficient vector length mismatch in row '{row}': expected ({exp_x}, {exp_y}), got ({got_x}, {got_y})")]
    RowDimensionMismatch {
        row: String,
        exp_x: usize,
        exp_y: usize,
        got_x: usize,
        got_y: usize,
    },
    #[error("Leader row '{row}' violates regime rule: cannot be marked as a follower certificate row")]
    RegimeRuleViolation { row: String },
    #[error("Malformed MibS/BOBILib .aux content: {reason}")]
    MalformedAux { reason: String },
    #[error("MIP-LP mode requires bilevel_allow_mip_lp = true")]
    MipLpDisallowed,
}

/// Canonical linear bilevel optimization problem:
/// - Leader: `min { c'x + d'y : A x + B y <= a }`
/// - Follower (internally stored as maximize): `max { f_max' y : C x + D y <= b, ly <= y <= uy }`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LinearBilevelProblem {
    pub name: String,
    pub mode: BilevelMode,
    pub leader_vars: Vec<VariableSpec>,
    pub follower_vars: Vec<VariableSpec>,
    pub leader_obj_x: Vec<f64>,
    pub leader_obj_y: Vec<f64>,
    /// Stored in **maximize** convention (Beers canonical convention).
    pub follower_obj_max: Vec<f64>,
    pub leader_rows: Vec<LinearRow>,
    /// Every follower row is stored strictly in `<=` convention.
    pub follower_rows: Vec<LinearRow>,
}

impl LinearBilevelProblem {
    pub fn new(
        name: impl Into<String>,
        mode: BilevelMode,
        leader_vars: Vec<VariableSpec>,
        follower_vars: Vec<VariableSpec>,
        leader_obj_x: Vec<f64>,
        leader_obj_y: Vec<f64>,
        follower_sense: ObjSense,
        follower_obj: Vec<f64>,
    ) -> Result<Self, BilevelModelError> {
        for v in leader_vars.iter().chain(follower_vars.iter()) {
            if !v.lower.is_finite() && v.lower != f64::NEG_INFINITY {
                return Err(BilevelModelError::NonFinite {
                    field: format!("var.{}.lower", v.name),
                });
            }
            if !v.upper.is_finite() && v.upper != f64::INFINITY {
                return Err(BilevelModelError::NonFinite {
                    field: format!("var.{}.upper", v.name),
                });
            }
            if v.lower > v.upper {
                return Err(BilevelModelError::InconsistentBounds {
                    name: v.name.clone(),
                    lower: v.lower,
                    upper: v.upper,
                });
            }
        }
        if leader_obj_x.len() != leader_vars.len()
            || leader_obj_y.len() != follower_vars.len()
            || follower_obj.len() != follower_vars.len()
        {
            return Err(BilevelModelError::RowDimensionMismatch {
                row: "<objective>".into(),
                exp_x: leader_vars.len(),
                exp_y: follower_vars.len(),
                got_x: leader_obj_x.len(),
                got_y: follower_obj.len(),
            });
        }
        if leader_obj_x
            .iter()
            .chain(leader_obj_y.iter())
            .chain(follower_obj.iter())
            .any(|c| !c.is_finite())
        {
            return Err(BilevelModelError::NonFinite {
                field: "objective".into(),
            });
        }

        // Beers convention: store follower objective in maximize form.
        let follower_obj_max = match follower_sense {
            ObjSense::Maximize => follower_obj,
            ObjSense::Minimize => follower_obj.into_iter().map(|v| -v).collect(),
        };

        Ok(Self {
            name: name.into(),
            mode,
            leader_vars,
            follower_vars,
            leader_obj_x,
            leader_obj_y,
            follower_obj_max,
            leader_rows: Vec::new(),
            follower_rows: Vec::new(),
        })
    }

    /// Adds a follower row, normalizing it into canonical `<=` form.
    pub fn add_follower_row(
        &mut self,
        name: impl Into<String>,
        leader_coeffs: Vec<f64>,
        follower_coeffs: Vec<f64>,
        sense: RowSense,
        rhs: f64,
    ) -> Result<(), BilevelModelError> {
        let name = name.into();
        self.check_row(&name, &leader_coeffs, &follower_coeffs, rhs)?;
        match sense {
            RowSense::Le => {
                self.follower_rows.push(LinearRow {
                    name,
                    leader_coeffs,
                    follower_coeffs,
                    rhs,
                    is_follower_row: true,
                });
            }
            RowSense::Ge => {
                // Negate `>=` rows to enforce canonical `<=` convention.
                self.follower_rows.push(LinearRow {
                    name,
                    leader_coeffs: leader_coeffs.into_iter().map(|v| -v).collect(),
                    follower_coeffs: follower_coeffs.into_iter().map(|v| -v).collect(),
                    rhs: -rhs,
                    is_follower_row: true,
                });
            }
            RowSense::Eq => {
                self.follower_rows.push(LinearRow {
                    name: format!("{name}__le"),
                    leader_coeffs: leader_coeffs.clone(),
                    follower_coeffs: follower_coeffs.clone(),
                    rhs,
                    is_follower_row: true,
                });
                self.follower_rows.push(LinearRow {
                    name: format!("{name}__ge"),
                    leader_coeffs: leader_coeffs.into_iter().map(|v| -v).collect(),
                    follower_coeffs: follower_coeffs.into_iter().map(|v| -v).collect(),
                    rhs: -rhs,
                    is_follower_row: true,
                });
            }
        }
        Ok(())
    }

    /// Adds a leader coupling row (`<=` form). Never enters follower KKT certificates.
    pub fn add_leader_row(
        &mut self,
        name: impl Into<String>,
        leader_coeffs: Vec<f64>,
        follower_coeffs: Vec<f64>,
        rhs: f64,
    ) -> Result<(), BilevelModelError> {
        let name = name.into();
        self.check_row(&name, &leader_coeffs, &follower_coeffs, rhs)?;
        self.leader_rows.push(LinearRow {
            name,
            leader_coeffs,
            follower_coeffs,
            rhs,
            is_follower_row: false,
        });
        Ok(())
    }

    /// Verifies the Beers regime rule: leader rows must never be marked as follower rows.
    pub fn validate_regime_rule(&self) -> Result<(), BilevelModelError> {
        for r in &self.leader_rows {
            if r.is_follower_row {
                return Err(BilevelModelError::RegimeRuleViolation {
                    row: r.name.clone(),
                });
            }
        }
        Ok(())
    }

    fn check_row(
        &self,
        name: &str,
        lc: &[f64],
        fc: &[f64],
        rhs: f64,
    ) -> Result<(), BilevelModelError> {
        if lc.len() != self.leader_vars.len() || fc.len() != self.follower_vars.len() {
            return Err(BilevelModelError::RowDimensionMismatch {
                row: name.into(),
                exp_x: self.leader_vars.len(),
                exp_y: self.follower_vars.len(),
                got_x: lc.len(),
                got_y: fc.len(),
            });
        }
        if !rhs.is_finite() || lc.iter().chain(fc.iter()).any(|v| !v.is_finite()) {
            return Err(BilevelModelError::NonFinite {
                field: format!("row.{name}"),
            });
        }
        Ok(())
    }
}

/// Parsed MibS/BOBILib `.aux` annotation declaring follower columns, rows, and objective.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AuxAnnotations {
    pub follower_col_indices: Vec<usize>,
    pub follower_row_indices: Vec<usize>,
    pub follower_obj_coeffs: Vec<f64>,
    pub sense: ObjSense,
}

/// Parses a strict subset of the MibS/BOBILib `.aux` format, refusing malformed input.
pub fn parse_mibs_aux(input: &str) -> Result<AuxAnnotations, BilevelModelError> {
    let mut n_cols: Option<usize> = None;
    let mut n_rows: Option<usize> = None;
    let mut follower_col_indices = Vec::new();
    let mut follower_row_indices = Vec::new();
    let mut follower_obj_coeffs = Vec::new();
    let mut sense = ObjSense::Minimize;

    for raw_line in input.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let key = parts
            .next()
            .ok_or_else(|| BilevelModelError::MalformedAux {
                reason: "empty directive".into(),
            })?;
        match key {
            "N" => {
                let v = parts.next().ok_or_else(|| BilevelModelError::MalformedAux {
                    reason: "missing column count after N".into(),
                })?;
                n_cols = Some(v.parse::<usize>().map_err(|_| BilevelModelError::MalformedAux {
                    reason: format!("invalid integer '{v}' after N"),
                })?);
            }
            "M" => {
                let v = parts.next().ok_or_else(|| BilevelModelError::MalformedAux {
                    reason: "missing row count after M".into(),
                })?;
                n_rows = Some(v.parse::<usize>().map_err(|_| BilevelModelError::MalformedAux {
                    reason: format!("invalid integer '{v}' after M"),
                })?);
            }
            "LC" => {
                let v = parts.next().ok_or_else(|| BilevelModelError::MalformedAux {
                    reason: "missing index after LC".into(),
                })?;
                follower_col_indices.push(v.parse::<usize>().map_err(|_| {
                    BilevelModelError::MalformedAux {
                        reason: format!("invalid column index '{v}'"),
                    }
                })?);
            }
            "LR" => {
                let v = parts.next().ok_or_else(|| BilevelModelError::MalformedAux {
                    reason: "missing index after LR".into(),
                })?;
                follower_row_indices.push(v.parse::<usize>().map_err(|_| {
                    BilevelModelError::MalformedAux {
                        reason: format!("invalid row index '{v}'"),
                    }
                })?);
            }
            "LO" => {
                let v = parts.next().ok_or_else(|| BilevelModelError::MalformedAux {
                    reason: "missing coefficient after LO".into(),
                })?;
                let c = v.parse::<f64>().map_err(|_| BilevelModelError::MalformedAux {
                    reason: format!("invalid objective coefficient '{v}'"),
                })?;
                if !c.is_finite() {
                    return Err(BilevelModelError::MalformedAux {
                        reason: format!("non-finite objective coefficient '{v}'"),
                    });
                }
                follower_obj_coeffs.push(c);
            }
            "OS" => {
                let v = parts.next().ok_or_else(|| BilevelModelError::MalformedAux {
                    reason: "missing sense after OS".into(),
                })?;
                sense = match v {
                    "1" => ObjSense::Minimize,
                    "-1" => ObjSense::Maximize,
                    other => {
                        return Err(BilevelModelError::MalformedAux {
                            reason: format!("OS must be 1 (min) or -1 (max), got '{other}'"),
                        })
                    }
                };
            }
            other => {
                return Err(BilevelModelError::MalformedAux {
                    reason: format!("unknown directive '{other}'"),
                });
            }
        }
    }

    let declared_cols = n_cols.ok_or_else(|| BilevelModelError::MalformedAux {
        reason: "missing required N directive".into(),
    })?;
    let declared_rows = n_rows.ok_or_else(|| BilevelModelError::MalformedAux {
        reason: "missing required M directive".into(),
    })?;
    if follower_col_indices.len() != declared_cols {
        return Err(BilevelModelError::MalformedAux {
            reason: format!(
                "expected {declared_cols} LC entries, got {}",
                follower_col_indices.len()
            ),
        });
    }
    if follower_row_indices.len() != declared_rows {
        return Err(BilevelModelError::MalformedAux {
            reason: format!(
                "expected {declared_rows} LR entries, got {}",
                follower_row_indices.len()
            ),
        });
    }
    if follower_obj_coeffs.len() != declared_cols {
        return Err(BilevelModelError::MalformedAux {
            reason: format!(
                "expected {declared_cols} LO entries, got {}",
                follower_obj_coeffs.len()
            ),
        });
    }

    Ok(AuxAnnotations {
        follower_col_indices,
        follower_row_indices,
        follower_obj_coeffs,
        sense,
    })
}
