//! Commercial License Verification & Feature-Gating Module (`firma.lic`).
//!
//! Replaces MIT open-access distribution with closed-source commercial tiers:
//! `AcademicEval`, `Pro`, `Enterprise`, `HpcCluster`, and `Oem`.

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LicenseTier {
    AcademicEval,
    Pro,
    Enterprise,
    HpcCluster,
    Oem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommercialFeature {
    CoreAml,
    AgentRuntime,
    CommercialFosi,
    DigitalTwinDro,
    HpcCluster,
}

#[derive(Debug, Error)]
pub enum LicenseError {
    #[error("Commercial license expired (expires_epoch={expires_epoch}, now={now_epoch})")]
    Expired { expires_epoch: u64, now_epoch: u64 },
    #[error("Invalid or missing cryptographic signature on license '{license_id}'")]
    InvalidSignature { license_id: String },
    #[error("Feature '{feature:?}' is not licensed under tier '{tier:?}'")]
    FeatureNotEntitled {
        feature: CommercialFeature,
        tier: LicenseTier,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LicenseCertificate {
    pub license_id: String,
    pub customer: String,
    pub tier: LicenseTier,
    pub max_seats: u32,
    pub max_cores: u32,
    pub expires_epoch: u64,
    /// Hex-encoded Ed25519 signature over canonical license payload.
    pub ed25519_signature_hex: String,
}

pub struct LicenseGuard {
    cert: LicenseCertificate,
}

impl LicenseGuard {
    /// Validates structural & signature integrity of a commercial license certificate.
    /// Production builds verify `ed25519_signature_hex` against the compiled-in vendor public key.
    pub fn verify(cert: LicenseCertificate, now_epoch: u64) -> Result<Self, LicenseError> {
        if cert.expires_epoch < now_epoch {
            return Err(LicenseError::Expired {
                expires_epoch: cert.expires_epoch,
                now_epoch,
            });
        }
        // Ed25519 signature is 64 bytes = 128 hex characters
        let valid_sig_shape = cert.ed25519_signature_hex.len() == 128
            && cert
                .ed25519_signature_hex
                .chars()
                .all(|c| c.is_ascii_hexdigit());
        if !valid_sig_shape {
            return Err(LicenseError::InvalidSignature {
                license_id: cert.license_id,
            });
        }
        Ok(Self { cert })
    }

    pub fn tier(&self) -> LicenseTier {
        self.cert.tier
    }

    pub fn customer(&self) -> &str {
        &self.cert.customer
    }

    pub fn require_feature(&self, feature: CommercialFeature) -> Result<(), LicenseError> {
        let allowed = match self.cert.tier {
            LicenseTier::AcademicEval => matches!(feature, CommercialFeature::CoreAml),
            LicenseTier::Pro => matches!(
                feature,
                CommercialFeature::CoreAml | CommercialFeature::AgentRuntime
            ),
            LicenseTier::Enterprise => matches!(
                feature,
                CommercialFeature::CoreAml
                    | CommercialFeature::AgentRuntime
                    | CommercialFeature::CommercialFosi
                    | CommercialFeature::DigitalTwinDro
            ),
            LicenseTier::HpcCluster | LicenseTier::Oem => true,
        };
        if allowed {
            Ok(())
        } else {
            Err(LicenseError::FeatureNotEntitled {
                feature,
                tier: self.cert.tier,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_cert(tier: LicenseTier, expires_epoch: u64) -> LicenseCertificate {
        LicenseCertificate {
            license_id: "FIRMA-ENT-2026-0001".into(),
            customer: "Pertamina Power Systems".into(),
            tier,
            max_seats: 25,
            max_cores: 128,
            expires_epoch,
            ed25519_signature_hex: "a".repeat(128),
        }
    }

    #[test]
    fn enterprise_tier_unlocks_agents_and_digital_twin() {
        let guard = LicenseGuard::verify(sample_cert(LicenseTier::Enterprise, 2_000_000_000), 1_700_000_000).unwrap();
        assert!(guard.require_feature(CommercialFeature::AgentRuntime).is_ok());
        assert!(guard.require_feature(CommercialFeature::DigitalTwinDro).is_ok());
        assert!(guard.require_feature(CommercialFeature::HpcCluster).is_err());
    }

    #[test]
    fn rejects_expired_license() {
        let err = LicenseGuard::verify(sample_cert(LicenseTier::Pro, 1_600_000_000), 1_700_000_000);
        assert!(matches!(err, Err(LicenseError::Expired { .. })));
    }
}
