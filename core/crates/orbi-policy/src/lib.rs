//! Deterministic privacy policy checks. Model output is never policy input.
#![forbid(unsafe_code)]

use orbi_types::{DataClass, ExecutionMode};
use std::fmt;

#[derive(Clone, PartialEq, Eq)]
pub struct CloudConsent {
    pub contract_id: String,
    pub provider: String,
    pub permitted_data_classes: Vec<DataClass>,
    pub purpose: String,
    pub expires_at_unix: u64,
    /// Exact residency regions the user approved for this provider contract.
    pub permitted_regions: Vec<String>,
    /// Maximum provider-side retention authorised by the user, in seconds.
    pub max_retention_seconds: u64,
    /// Orbi's default cloud contract rejects provider training on user content.
    pub provider_training: bool,
    /// SHA-256 digest of the reviewed provider terms/version.
    pub terms_sha256: String,
    /// Opaque, one-contract receipt verified by the Trust Authority.
    pub authorization_receipt: String,
}

impl fmt::Debug for CloudConsent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CloudConsent")
            .field("contract_id", &self.contract_id)
            .field("provider", &self.provider)
            .field("permitted_data_classes", &self.permitted_data_classes)
            .field("purpose", &self.purpose)
            .field("expires_at_unix", &self.expires_at_unix)
            .field("permitted_regions", &self.permitted_regions)
            .field("max_retention_seconds", &self.max_retention_seconds)
            .field("provider_training", &self.provider_training)
            .field("terms_sha256", &self.terms_sha256)
            .field("authorization_receipt", &"[REDACTED]")
            .finish()
    }
}

/// Implemented only by the protected Trust Authority in the real deployment.
/// The verifier checks a user-approved, signed receipt over the complete contract.
pub trait CloudConsentReceiptVerifier {
    fn verify_receipt(&self, consent: &CloudConsent) -> bool;
}

/// Consulted at each egress decision so a cached verified receipt cannot
/// outlive a revocation. Production implementation calls the Trust Authority.
pub trait CloudConsentStatusVerifier {
    fn is_active(&self, contract_id: &str, now_unix: u64) -> bool;
}

#[derive(Clone, PartialEq, Eq)]
pub struct VerifiedCloudConsent(CloudConsent);

impl fmt::Debug for VerifiedCloudConsent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("VerifiedCloudConsent")
            .field(&self.0)
            .finish()
    }
}

impl VerifiedCloudConsent {
    pub fn verify<V: CloudConsentReceiptVerifier>(
        consent: CloudConsent,
        verifier: &V,
    ) -> Result<Self, &'static str> {
        if consent.contract_id.trim().is_empty() || consent.authorization_receipt.trim().is_empty()
        {
            return Err("cloud consent receipt is incomplete");
        }
        if !verifier.verify_receipt(&consent) {
            return Err("cloud consent receipt is not valid");
        }
        Ok(Self(consent))
    }

    fn consent(&self) -> &CloudConsent {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyContext {
    pub mode: ExecutionMode,
    pub data_class: DataClass,
    pub requested_purpose: String,
    pub now_unix: u64,
    pub requested_region: String,
    pub requested_retention_seconds: u64,
    pub cloud_consent: Option<VerifiedCloudConsent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyDecision {
    LocalPermitted,
    CloudPermitted {
        provider: String,
        contract_id: String,
    },
    CloudDenied(&'static str),
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub fn evaluate_cloud<V: CloudConsentStatusVerifier>(
    context: &PolicyContext,
    status: &V,
) -> PolicyDecision {
    if context.mode == ExecutionMode::LocalOnly {
        return PolicyDecision::CloudDenied("local-only mode");
    }
    if context.mode != ExecutionMode::CloudAllowed && context.mode != ExecutionMode::Auto {
        return PolicyDecision::CloudDenied("cloud mode not enabled");
    }
    if context.data_class == DataClass::Restricted {
        return PolicyDecision::CloudDenied("restricted data cannot leave the device");
    }
    let Some(verified) = &context.cloud_consent else {
        return PolicyDecision::CloudDenied("explicit verified cloud consent missing");
    };
    let consent = verified.consent();
    if !status.is_active(&consent.contract_id, context.now_unix) {
        return PolicyDecision::CloudDenied("cloud consent is revoked or inactive");
    }
    if consent.provider.trim().is_empty()
        || consent.purpose.trim().is_empty()
        || context.requested_purpose.trim().is_empty()
    {
        return PolicyDecision::CloudDenied("provider and purpose must be explicit");
    }
    if consent.expires_at_unix <= context.now_unix {
        return PolicyDecision::CloudDenied("cloud consent expired");
    }
    if consent.purpose != context.requested_purpose {
        return PolicyDecision::CloudDenied("consent purpose mismatch");
    }
    if !consent.permitted_data_classes.contains(&context.data_class) {
        return PolicyDecision::CloudDenied("data class not permitted");
    }
    if context.requested_region.trim().is_empty()
        || !consent
            .permitted_regions
            .iter()
            .any(|region| region == &context.requested_region)
    {
        return PolicyDecision::CloudDenied("execution region is not explicitly permitted");
    }
    if context.requested_retention_seconds > consent.max_retention_seconds {
        return PolicyDecision::CloudDenied("requested retention exceeds user approval");
    }
    if consent.provider_training {
        return PolicyDecision::CloudDenied("provider training on user content is not permitted");
    }
    if !is_sha256_hex(&consent.terms_sha256) {
        return PolicyDecision::CloudDenied("provider terms digest is invalid");
    }
    PolicyDecision::CloudPermitted {
        provider: consent.provider.clone(),
        contract_id: consent.contract_id.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestReceiptVerifier;
    impl CloudConsentReceiptVerifier for TestReceiptVerifier {
        fn verify_receipt(&self, consent: &CloudConsent) -> bool {
            consent.authorization_receipt == format!("signed-test-receipt:{}", consent.contract_id)
        }
    }
    impl CloudConsentStatusVerifier for TestReceiptVerifier {
        fn is_active(&self, contract_id: &str, _now_unix: u64) -> bool {
            contract_id == "contract-001"
        }
    }

    fn raw_consent() -> CloudConsent {
        let mut consent = CloudConsent {
            contract_id: "contract-001".into(),
            provider: "approved-provider".into(),
            permitted_data_classes: vec![DataClass::Sensitive],
            purpose: "summarize-selected-document".into(),
            expires_at_unix: 500,
            permitted_regions: vec!["in".into()],
            max_retention_seconds: 3600,
            provider_training: false,
            terms_sha256: "a".repeat(64),
            authorization_receipt: String::new(),
        };
        consent.authorization_receipt = format!("signed-test-receipt:{}", consent.contract_id);
        consent
    }

    fn verified_consent() -> VerifiedCloudConsent {
        VerifiedCloudConsent::verify(raw_consent(), &TestReceiptVerifier).expect("test receipt")
    }

    fn context(mode: ExecutionMode, consent: Option<VerifiedCloudConsent>) -> PolicyContext {
        PolicyContext {
            mode,
            data_class: DataClass::Sensitive,
            requested_purpose: "summarize-selected-document".into(),
            now_unix: 100,
            requested_region: "in".into(),
            requested_retention_seconds: 60,
            cloud_consent: consent,
        }
    }

    #[test]
    fn cloud_is_denied_without_verified_consent() {
        assert_eq!(
            evaluate_cloud(&context(ExecutionMode::Auto, None), &TestReceiptVerifier),
            PolicyDecision::CloudDenied("explicit verified cloud consent missing")
        );
    }

    #[test]
    fn receipt_must_be_verified_before_policy_evaluation() {
        let mut consent = raw_consent();
        consent.authorization_receipt = "caller-claimed-approval".into();
        assert_eq!(
            VerifiedCloudConsent::verify(consent, &TestReceiptVerifier).err(),
            Some("cloud consent receipt is not valid")
        );
    }

    #[test]
    fn local_only_cannot_be_overridden_by_consent() {
        assert_eq!(
            evaluate_cloud(
                &context(ExecutionMode::LocalOnly, Some(verified_consent())),
                &TestReceiptVerifier
            ),
            PolicyDecision::CloudDenied("local-only mode")
        );
    }

    #[test]
    fn restricted_data_never_routes_to_cloud_even_with_consent() {
        let mut context = context(ExecutionMode::CloudAllowed, Some(verified_consent()));
        context.data_class = DataClass::Restricted;
        assert_eq!(
            evaluate_cloud(&context, &TestReceiptVerifier),
            PolicyDecision::CloudDenied("restricted data cannot leave the device")
        );
    }

    #[test]
    fn purpose_must_match() {
        let mut context = context(ExecutionMode::CloudAllowed, Some(verified_consent()));
        context.requested_purpose = "other-purpose".into();
        assert_eq!(
            evaluate_cloud(&context, &TestReceiptVerifier),
            PolicyDecision::CloudDenied("consent purpose mismatch")
        );
    }

    #[test]
    fn cloud_requires_explicit_region_retention_and_terms_contract() {
        let mut context = context(ExecutionMode::CloudAllowed, Some(verified_consent()));
        context.requested_region = "us".into();
        assert_eq!(
            evaluate_cloud(&context, &TestReceiptVerifier),
            PolicyDecision::CloudDenied("execution region is not explicitly permitted")
        );

        context.requested_region = "in".into();
        context.requested_retention_seconds = 3601;
        assert_eq!(
            evaluate_cloud(&context, &TestReceiptVerifier),
            PolicyDecision::CloudDenied("requested retention exceeds user approval")
        );

        context.requested_retention_seconds = 60;
        let mut consent = raw_consent();
        consent.provider_training = true;
        context.cloud_consent = Some(
            VerifiedCloudConsent::verify(consent, &TestReceiptVerifier).expect("valid receipt"),
        );
        assert_eq!(
            evaluate_cloud(&context, &TestReceiptVerifier),
            PolicyDecision::CloudDenied("provider training on user content is not permitted")
        );
    }

    #[test]
    fn malformed_provider_terms_digest_fails_closed() {
        let mut consent = raw_consent();
        consent.terms_sha256 = "not-a-digest".into();
        let context = context(
            ExecutionMode::CloudAllowed,
            Some(
                VerifiedCloudConsent::verify(consent, &TestReceiptVerifier).expect("valid receipt"),
            ),
        );
        assert_eq!(
            evaluate_cloud(&context, &TestReceiptVerifier),
            PolicyDecision::CloudDenied("provider terms digest is invalid")
        );
    }
    struct RevokedStatus;
    impl CloudConsentStatusVerifier for RevokedStatus {
        fn is_active(&self, _contract_id: &str, _now_unix: u64) -> bool {
            false
        }
    }

    #[test]
    fn previously_verified_consent_is_rechecked_for_revocation() {
        let context = context(ExecutionMode::CloudAllowed, Some(verified_consent()));
        assert_eq!(
            evaluate_cloud(&context, &RevokedStatus),
            PolicyDecision::CloudDenied("cloud consent is revoked or inactive")
        );
    }
}
