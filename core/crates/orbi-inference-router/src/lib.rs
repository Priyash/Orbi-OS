//! Privacy-constrained local/cloud inference placement.
#![forbid(unsafe_code)]

use orbi_policy::{evaluate_cloud, CloudConsentStatusVerifier, PolicyContext, PolicyDecision};
use orbi_types::{ExecutionLocation, ExecutionMode, ModelProfile};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceProfile {
    pub available_memory_mb: u64,
    pub thermal_ok: bool,
    pub battery_ok: bool,
    pub network_available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteReason {
    LocalFit,
    LocalUnavailableCloudApproved,
    LocalOnlyInsufficient,
    CloudNotPermitted,
    NoSuitableModel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteDecision {
    pub location: ExecutionLocation,
    pub model_id: Option<String>,
    pub provider: Option<String>,
    /// Exact Trust Authority contract authorising any cloud egress.
    pub consent_contract_id: Option<String>,
    pub reason: RouteReason,
}

pub fn route(
    device: DeviceProfile,
    local_models: &[ModelProfile],
    cloud_models: &[ModelProfile],
    policy: &PolicyContext,
    consent_status: &impl CloudConsentStatusVerifier,
) -> RouteDecision {
    let local = local_models.iter().find(|m| {
        m.location == ExecutionLocation::OnDevice
            && m.supports_task_class
            && m.required_memory_mb <= device.available_memory_mb
            && device.thermal_ok
            && device.battery_ok
    });

    if let Some(model) = local {
        return RouteDecision {
            location: ExecutionLocation::OnDevice,
            model_id: Some(model.id.clone()),
            provider: None,
            consent_contract_id: None,
            reason: RouteReason::LocalFit,
        };
    }

    if policy.mode == ExecutionMode::LocalOnly {
        return RouteDecision {
            location: ExecutionLocation::None,
            model_id: None,
            provider: None,
            consent_contract_id: None,
            reason: RouteReason::LocalOnlyInsufficient,
        };
    }

    if !device.network_available {
        return RouteDecision {
            location: ExecutionLocation::None,
            model_id: None,
            provider: None,
            consent_contract_id: None,
            reason: RouteReason::NoSuitableModel,
        };
    }

    let consent = evaluate_cloud(policy, consent_status);
    let (provider, contract_id) = match consent {
        PolicyDecision::CloudPermitted {
            provider,
            contract_id,
        } => (provider, contract_id),
        PolicyDecision::LocalPermitted | PolicyDecision::CloudDenied(_) => {
            return RouteDecision {
                location: ExecutionLocation::None,
                model_id: None,
                provider: None,
                consent_contract_id: None,
                reason: RouteReason::CloudNotPermitted,
            };
        }
    };

    let cloud = cloud_models.iter().find(|m| {
        m.location == ExecutionLocation::ApprovedCloud
            && m.supports_task_class
            && m.provider.as_deref() == Some(provider.as_str())
    });

    match cloud {
        Some(model) => RouteDecision {
            location: ExecutionLocation::ApprovedCloud,
            model_id: Some(model.id.clone()),
            provider: Some(provider),
            consent_contract_id: Some(contract_id),
            reason: RouteReason::LocalUnavailableCloudApproved,
        },
        None => RouteDecision {
            location: ExecutionLocation::None,
            model_id: None,
            provider: None,
            consent_contract_id: None,
            reason: RouteReason::NoSuitableModel,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbi_policy::{
        CloudConsent, CloudConsentReceiptVerifier, CloudConsentStatusVerifier, VerifiedCloudConsent,
    };
    use orbi_types::{DataClass, ExecutionMode};

    struct TestReceiptVerifier;
    impl CloudConsentReceiptVerifier for TestReceiptVerifier {
        fn verify_receipt(&self, consent: &CloudConsent) -> bool {
            consent.authorization_receipt == format!("signed-test-receipt:{}", consent.contract_id)
        }
    }
    impl CloudConsentStatusVerifier for TestReceiptVerifier {
        fn is_active(&self, contract_id: &str, _now_unix: u64) -> bool {
            contract_id == "router-contract"
        }
    }

    fn test_consent() -> VerifiedCloudConsent {
        let mut consent = CloudConsent {
            contract_id: "router-contract".into(),
            provider: "provider-a".into(),
            permitted_data_classes: vec![DataClass::Sensitive],
            purpose: "answer-user-request".into(),
            expires_at_unix: 100,
            permitted_regions: vec!["in".into()],
            max_retention_seconds: 3600,
            provider_training: false,
            terms_sha256: "a".repeat(64),
            authorization_receipt: String::new(),
        };
        consent.authorization_receipt = format!("signed-test-receipt:{}", consent.contract_id);
        VerifiedCloudConsent::verify(consent, &TestReceiptVerifier).expect("test receipt")
    }

    fn policy(mode: ExecutionMode, consent: Option<VerifiedCloudConsent>) -> PolicyContext {
        PolicyContext {
            mode,
            data_class: DataClass::Sensitive,
            requested_purpose: "answer-user-request".into(),
            now_unix: 10,
            requested_region: "in".into(),
            requested_retention_seconds: 60,
            cloud_consent: consent,
        }
    }

    #[test]
    fn local_model_wins_in_auto_mode() {
        let local = ModelProfile {
            id: "small-local".into(),
            location: ExecutionLocation::OnDevice,
            required_memory_mb: 1024,
            supports_task_class: true,
            provider: None,
        };
        let device = DeviceProfile {
            available_memory_mb: 2048,
            thermal_ok: true,
            battery_ok: true,
            network_available: true,
        };
        let result = route(
            device,
            &[local],
            &[],
            &policy(ExecutionMode::Auto, None),
            &TestReceiptVerifier,
        );
        assert_eq!(result.location, ExecutionLocation::OnDevice);
    }

    #[test]
    fn cloud_is_never_a_silent_fallback() {
        let cloud = ModelProfile {
            id: "remote-model".into(),
            location: ExecutionLocation::ApprovedCloud,
            required_memory_mb: 0,
            supports_task_class: true,
            provider: Some("provider-a".into()),
        };
        let device = DeviceProfile {
            available_memory_mb: 0,
            thermal_ok: false,
            battery_ok: false,
            network_available: true,
        };
        let result = route(
            device,
            &[],
            &[cloud],
            &policy(ExecutionMode::Auto, None),
            &TestReceiptVerifier,
        );
        assert_eq!(result.location, ExecutionLocation::None);
        assert_eq!(result.reason, RouteReason::CloudNotPermitted);
    }

    #[test]
    fn cloud_requires_matching_explicit_consent() {
        let cloud = ModelProfile {
            id: "remote-model".into(),
            location: ExecutionLocation::ApprovedCloud,
            required_memory_mb: 0,
            supports_task_class: true,
            provider: Some("provider-a".into()),
        };
        let consent = test_consent();
        let device = DeviceProfile {
            available_memory_mb: 0,
            thermal_ok: false,
            battery_ok: false,
            network_available: true,
        };
        let result = route(
            device,
            &[],
            &[cloud],
            &policy(ExecutionMode::CloudAllowed, Some(consent)),
            &TestReceiptVerifier,
        );
        assert_eq!(result.location, ExecutionLocation::ApprovedCloud);
        assert_eq!(
            result.consent_contract_id.as_deref(),
            Some("router-contract")
        );
    }
}
