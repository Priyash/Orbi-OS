//! Deterministic execution placement across local, enrolled-peer and approved-cloud nodes.
//! Placement is subordinate to policy: resource fit never overrides data residency or consent.
#![forbid(unsafe_code)]

use orbi_policy::{
    evaluate_cloud, CloudConsentStatusVerifier, PolicyContext, PolicyDecision, VerifiedCloudConsent,
};
use orbi_types::{DataClass, ExecutionMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    OriginDevice,
    EnrolledPeer,
    ApprovedCloud,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComputeNode {
    pub node_id: String,
    pub kind: NodeKind,
    /// Signed enrollment/attestation envelope. Its claims are not trusted until
    /// the platform enrollment authority verifies the signature and revocation.
    pub attestation: NodeAttestation,
    pub available_memory_mb: u64,
    pub available_cpu_millis: u64,
    pub accelerator_available: bool,
    pub thermals_ok: bool,
    pub supported_workloads: Vec<String>,
    pub accepted_data_classes: Vec<DataClass>,
    pub provider: Option<String>,
    pub region: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeAttestation {
    pub subject_node_id: String,
    pub trust_domain_id: String,
    pub valid_until_unix: u64,
    pub measurement_sha256: String,
    pub issuer_id: String,
    pub signature: Vec<u8>,
}

/// Implemented by the trusted device-enrollment service. Production validation
/// must verify the signature over the complete node descriptor, hardware
/// measurement, trust domain, expiry and current revocation state.
pub trait NodeAttestationVerifier {
    fn verify(&self, node: &ComputeNode, now_unix: u64) -> bool;
}

#[derive(Clone, PartialEq, Eq)]
pub struct PeerExecutionConsent {
    pub grant_id: String,
    pub peer_node_id: String,
    pub trust_domain_id: String,
    pub purpose: String,
    pub permitted_data_classes: Vec<DataClass>,
    pub expires_at_unix: u64,
    pub max_retention_seconds: u64,
    pub authorization_receipt: String,
}

impl std::fmt::Debug for PeerExecutionConsent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PeerExecutionConsent")
            .field("grant_id", &self.grant_id)
            .field("peer_node_id", &self.peer_node_id)
            .field("trust_domain_id", &self.trust_domain_id)
            .field("purpose", &self.purpose)
            .field("permitted_data_classes", &self.permitted_data_classes)
            .field("expires_at_unix", &self.expires_at_unix)
            .field("max_retention_seconds", &self.max_retention_seconds)
            .field("authorization_receipt", &"[REDACTED]")
            .finish()
    }
}

pub trait PeerExecutionConsentVerifier {
    fn verify_receipt(&self, consent: &PeerExecutionConsent) -> bool;
    fn is_active(&self, grant_id: &str, now_unix: u64) -> bool;
}

#[derive(Clone, PartialEq, Eq)]
pub struct VerifiedPeerExecutionConsent(PeerExecutionConsent);

impl std::fmt::Debug for VerifiedPeerExecutionConsent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("VerifiedPeerExecutionConsent")
            .field(&self.0)
            .finish()
    }
}

impl VerifiedPeerExecutionConsent {
    pub fn verify<V: PeerExecutionConsentVerifier>(
        consent: PeerExecutionConsent,
        verifier: &V,
    ) -> Result<Self, &'static str> {
        if consent.grant_id.trim().is_empty()
            || consent.peer_node_id.trim().is_empty()
            || consent.authorization_receipt.trim().is_empty()
            || !verifier.verify_receipt(&consent)
        {
            return Err("peer execution consent receipt is invalid or incomplete");
        }
        Ok(Self(consent))
    }

    fn consent(&self) -> &PeerExecutionConsent {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkloadRequirements {
    pub workload_id: String,
    pub minimum_memory_mb: u64,
    pub minimum_cpu_millis: u64,
    pub requires_accelerator: bool,
    pub data_class: DataClass,
    pub purpose: String,
    pub requested_retention_seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacementPolicy {
    pub mode: ExecutionMode,
    pub required_trust_domain: String,
    pub now_unix: u64,
    pub peer_consent: Option<VerifiedPeerExecutionConsent>,
    pub cloud_consent: Option<VerifiedCloudConsent>,
    pub required_region: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlacementReason {
    OriginDeviceFit,
    EnrolledPeerFit,
    ExplicitlyApprovedCloud,
    LocalOnly,
    NoPolicyCompliantNode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacementDecision {
    pub node_id: Option<String>,
    /// Trust Authority receipt identifier used for a non-local placement.
    pub authorization_ref: Option<String>,
    pub reason: PlacementReason,
}

fn resource_fit<V: NodeAttestationVerifier>(
    node: &ComputeNode,
    workload: &WorkloadRequirements,
    now_unix: u64,
    verifier: &V,
) -> bool {
    verifier.verify(node, now_unix)
        && node.attestation.subject_node_id == node.node_id
        && node.attestation.valid_until_unix > now_unix
        && node.available_memory_mb >= workload.minimum_memory_mb
        && node.available_cpu_millis >= workload.minimum_cpu_millis
        && (!workload.requires_accelerator || node.accelerator_available)
        && node.thermals_ok
        && node
            .supported_workloads
            .iter()
            .any(|id| id == &workload.workload_id)
        && node.accepted_data_classes.contains(&workload.data_class)
}

pub fn place<V: NodeAttestationVerifier>(
    nodes: &[ComputeNode],
    workload: &WorkloadRequirements,
    policy: &PlacementPolicy,
    verifier: &V,
    consent_status: &impl CloudConsentStatusVerifier,
    peer_status: &impl PeerExecutionConsentVerifier,
) -> PlacementDecision {
    if let Some(local) = nodes.iter().find(|node| {
        !policy.required_trust_domain.trim().is_empty()
            && node.kind == NodeKind::OriginDevice
            && node.attestation.trust_domain_id == policy.required_trust_domain
            && policy
                .required_region
                .as_ref()
                .map_or(true, |region| node.region.as_ref() == Some(region))
            && resource_fit(node, workload, policy.now_unix, verifier)
    }) {
        return PlacementDecision {
            node_id: Some(local.node_id.clone()),
            authorization_ref: None,
            reason: PlacementReason::OriginDeviceFit,
        };
    }

    if policy.mode == ExecutionMode::LocalOnly {
        return PlacementDecision {
            node_id: None,
            authorization_ref: None,
            reason: PlacementReason::LocalOnly,
        };
    }

    if workload.data_class != DataClass::Restricted
        && !policy.required_trust_domain.trim().is_empty()
    {
        if let Some(consent) = &policy.peer_consent {
            let grant = consent.consent();
            if peer_status.is_active(&grant.grant_id, policy.now_unix)
                && grant.expires_at_unix > policy.now_unix
                && grant.trust_domain_id == policy.required_trust_domain
                && grant.purpose == workload.purpose
                && grant.permitted_data_classes.contains(&workload.data_class)
                && workload.requested_retention_seconds <= grant.max_retention_seconds
            {
                if let Some(peer) = nodes.iter().find(|node| {
                    node.kind == NodeKind::EnrolledPeer
                        && node.node_id == grant.peer_node_id
                        && node.attestation.trust_domain_id == policy.required_trust_domain
                        && policy
                            .required_region
                            .as_ref()
                            .map_or(true, |region| node.region.as_ref() == Some(region))
                        && resource_fit(node, workload, policy.now_unix, verifier)
                }) {
                    return PlacementDecision {
                        node_id: Some(peer.node_id.clone()),
                        authorization_ref: Some(grant.grant_id.clone()),
                        reason: PlacementReason::EnrolledPeerFit,
                    };
                }
            }
        }
    }

    if workload.data_class == DataClass::Restricted {
        return PlacementDecision {
            node_id: None,
            authorization_ref: None,
            reason: PlacementReason::NoPolicyCompliantNode,
        };
    }

    let cloud_policy = PolicyContext {
        mode: policy.mode,
        data_class: workload.data_class,
        requested_purpose: workload.purpose.clone(),
        now_unix: policy.now_unix,
        requested_region: policy.required_region.clone().unwrap_or_default(),
        requested_retention_seconds: workload.requested_retention_seconds,
        cloud_consent: policy.cloud_consent.clone(),
    };
    let (permitted_provider, contract_id) = match evaluate_cloud(&cloud_policy, consent_status) {
        PolicyDecision::CloudPermitted {
            provider,
            contract_id,
        } => (provider, contract_id),
        PolicyDecision::LocalPermitted | PolicyDecision::CloudDenied(_) => {
            return PlacementDecision {
                node_id: None,
                authorization_ref: None,
                reason: PlacementReason::NoPolicyCompliantNode,
            };
        }
    };

    if let Some(cloud) = nodes.iter().find(|node| {
        node.kind == NodeKind::ApprovedCloud
            && node.provider.as_deref() == Some(permitted_provider.as_str())
            && policy
                .required_region
                .as_ref()
                .map_or(true, |region| node.region.as_ref() == Some(region))
            && resource_fit(node, workload, policy.now_unix, verifier)
    }) {
        return PlacementDecision {
            node_id: Some(cloud.node_id.clone()),
            authorization_ref: Some(contract_id),
            reason: PlacementReason::ExplicitlyApprovedCloud,
        };
    }

    PlacementDecision {
        node_id: None,
        authorization_ref: None,
        reason: PlacementReason::NoPolicyCompliantNode,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbi_policy::{CloudConsent, CloudConsentReceiptVerifier};

    struct TestReceiptVerifier;
    impl CloudConsentReceiptVerifier for TestReceiptVerifier {
        fn verify_receipt(&self, consent: &CloudConsent) -> bool {
            consent.authorization_receipt == format!("signed-test-receipt:{}", consent.contract_id)
        }
    }
    impl CloudConsentStatusVerifier for TestReceiptVerifier {
        fn is_active(&self, contract_id: &str, _now_unix: u64) -> bool {
            contract_id == "resource-contract"
        }
    }

    fn verified_consent() -> VerifiedCloudConsent {
        let mut consent = CloudConsent {
            contract_id: "resource-contract".into(),
            provider: "provider-x".into(),
            permitted_data_classes: vec![DataClass::Sensitive],
            purpose: "summarise-selected-content".into(),
            expires_at_unix: 500,
            permitted_regions: vec!["in".into()],
            max_retention_seconds: 3600,
            provider_training: false,
            terms_sha256: "a".repeat(64),
            authorization_receipt: String::new(),
        };
        consent.authorization_receipt = format!("signed-test-receipt:{}", consent.contract_id);
        VerifiedCloudConsent::verify(consent, &TestReceiptVerifier).expect("test receipt")
    }

    struct TestPeerConsentVerifier;
    impl PeerExecutionConsentVerifier for TestPeerConsentVerifier {
        fn verify_receipt(&self, consent: &PeerExecutionConsent) -> bool {
            consent.authorization_receipt == format!("peer-test:{}", consent.grant_id)
        }
        fn is_active(&self, grant_id: &str, _now_unix: u64) -> bool {
            grant_id == "peer-grant-1"
        }
    }

    fn peer_consent(peer_node_id: &str, purpose: &str) -> VerifiedPeerExecutionConsent {
        let mut consent = PeerExecutionConsent {
            grant_id: "peer-grant-1".into(),
            peer_node_id: peer_node_id.into(),
            trust_domain_id: "user-domain".into(),
            purpose: purpose.into(),
            permitted_data_classes: vec![DataClass::Sensitive],
            expires_at_unix: 500,
            max_retention_seconds: 3600,
            authorization_receipt: String::new(),
        };
        consent.authorization_receipt = format!("peer-test:{}", consent.grant_id);
        VerifiedPeerExecutionConsent::verify(consent, &TestPeerConsentVerifier)
            .expect("peer receipt")
    }

    struct TestAttestationVerifier;
    impl NodeAttestationVerifier for TestAttestationVerifier {
        fn verify(&self, node: &ComputeNode, now_unix: u64) -> bool {
            node.attestation.subject_node_id == node.node_id
                && node.attestation.valid_until_unix > now_unix
                && node.attestation.measurement_sha256.len() == 64
                && !node.attestation.signature.is_empty()
                && !node.attestation.issuer_id.is_empty()
        }
    }

    fn verifier() -> TestAttestationVerifier {
        TestAttestationVerifier
    }

    fn workload() -> WorkloadRequirements {
        WorkloadRequirements {
            workload_id: "summarise".into(),
            minimum_memory_mb: 512,
            minimum_cpu_millis: 500,
            requires_accelerator: false,
            data_class: DataClass::Sensitive,
            purpose: "summarise-selected-content".into(),
            requested_retention_seconds: 60,
        }
    }

    fn node(id: &str, kind: NodeKind) -> ComputeNode {
        ComputeNode {
            node_id: id.into(),
            kind,
            attestation: NodeAttestation {
                subject_node_id: id.into(),
                trust_domain_id: "user-domain".into(),
                valid_until_unix: 10_000,
                measurement_sha256: "a".repeat(64),
                issuer_id: "enrollment-authority".into(),
                signature: vec![1, 2, 3],
            },
            available_memory_mb: 2048,
            available_cpu_millis: 2000,
            accelerator_available: true,
            thermals_ok: true,
            supported_workloads: vec!["summarise".into()],
            accepted_data_classes: vec![DataClass::Sensitive],
            provider: None,
            region: None,
        }
    }

    fn policy(mode: ExecutionMode) -> PlacementPolicy {
        PlacementPolicy {
            mode,
            required_trust_domain: "user-domain".into(),
            now_unix: 100,
            peer_consent: None,
            cloud_consent: None,
            required_region: None,
        }
    }

    #[test]
    fn origin_device_always_wins_when_it_fits() {
        let nodes = vec![
            node("peer-1", NodeKind::EnrolledPeer),
            node("device", NodeKind::OriginDevice),
        ];
        let decision = place(
            &nodes,
            &workload(),
            &PlacementPolicy {
                peer_consent: Some(peer_consent("peer-1", "summarise-selected-content")),
                ..policy(ExecutionMode::Auto)
            },
            &verifier(),
            &TestReceiptVerifier,
            &TestPeerConsentVerifier,
        );
        assert_eq!(decision.node_id.as_deref(), Some("device"));
        assert_eq!(decision.reason, PlacementReason::OriginDeviceFit);
    }

    #[test]
    fn peer_execution_requires_exact_task_bound_consent() {
        let nodes = vec![node("peer-1", NodeKind::EnrolledPeer)];
        let denied = place(
            &nodes,
            &workload(),
            &policy(ExecutionMode::Auto),
            &verifier(),
            &TestReceiptVerifier,
            &TestPeerConsentVerifier,
        );
        assert_eq!(denied.node_id, None);

        let granted_policy = PlacementPolicy {
            peer_consent: Some(peer_consent("peer-1", "summarise-selected-content")),
            ..policy(ExecutionMode::Auto)
        };
        let allowed = place(
            &nodes,
            &workload(),
            &granted_policy,
            &verifier(),
            &TestReceiptVerifier,
            &TestPeerConsentVerifier,
        );
        assert_eq!(allowed.node_id.as_deref(), Some("peer-1"));
        assert_eq!(allowed.authorization_ref.as_deref(), Some("peer-grant-1"));

        let mismatched = PlacementPolicy {
            peer_consent: Some(peer_consent("peer-1", "different-purpose")),
            ..policy(ExecutionMode::Auto)
        };
        let denied = place(
            &nodes,
            &workload(),
            &mismatched,
            &verifier(),
            &TestReceiptVerifier,
            &TestPeerConsentVerifier,
        );
        assert_eq!(denied.node_id, None);
    }

    #[test]
    fn restricted_workload_stays_on_origin_device() {
        let mut restricted = workload();
        restricted.data_class = DataClass::Restricted;
        let mut local = node("device", NodeKind::OriginDevice);
        local.accepted_data_classes.push(DataClass::Restricted);
        let peer = node("peer", NodeKind::EnrolledPeer);
        let chosen = place(
            &[peer],
            &restricted,
            &PlacementPolicy {
                peer_consent: Some(peer_consent("peer", "summarise-selected-content")),
                ..policy(ExecutionMode::Auto)
            },
            &verifier(),
            &TestReceiptVerifier,
            &TestPeerConsentVerifier,
        );
        assert_eq!(chosen.node_id, None);
        let chosen = place(
            &[local],
            &restricted,
            &policy(ExecutionMode::Auto),
            &verifier(),
            &TestReceiptVerifier,
            &TestPeerConsentVerifier,
        );
        assert_eq!(chosen.node_id.as_deref(), Some("device"));
    }

    #[test]
    fn expired_device_attestation_is_not_a_placement_candidate() {
        let mut peer = node("peer-1", NodeKind::EnrolledPeer);
        peer.attestation.valid_until_unix = 99;
        let decision = place(
            &[peer],
            &workload(),
            &PlacementPolicy {
                peer_consent: Some(peer_consent("peer-1", "summarise-selected-content")),
                ..policy(ExecutionMode::Auto)
            },
            &verifier(),
            &TestReceiptVerifier,
            &TestPeerConsentVerifier,
        );
        assert_eq!(decision.node_id, None);
    }

    #[test]
    fn missing_or_invalid_node_attestation_never_qualifies_for_execution() {
        let mut peer = node("peer-1", NodeKind::EnrolledPeer);
        peer.attestation.signature.clear();
        let decision = place(
            &[peer],
            &workload(),
            &PlacementPolicy {
                peer_consent: Some(peer_consent("peer-1", "summarise-selected-content")),
                ..policy(ExecutionMode::Auto)
            },
            &verifier(),
            &TestReceiptVerifier,
            &TestPeerConsentVerifier,
        );
        assert_eq!(decision.node_id, None);
    }

    #[test]
    fn cloud_requires_provider_purpose_data_class_and_expiry_consent() {
        let mut cloud = node("cloud-1", NodeKind::ApprovedCloud);
        cloud.provider = Some("provider-x".into());
        cloud.region = Some("in".into());
        let consent = verified_consent();
        let allowed = place(
            &[cloud.clone()],
            &workload(),
            &PlacementPolicy {
                mode: ExecutionMode::CloudAllowed,
                required_trust_domain: "user-domain".into(),
                now_unix: 100,
                peer_consent: None,
                cloud_consent: Some(consent.clone()),
                required_region: Some("in".into()),
            },
            &verifier(),
            &TestReceiptVerifier,
            &TestPeerConsentVerifier,
        );
        assert_eq!(allowed.node_id.as_deref(), Some("cloud-1"));
        assert_eq!(
            allowed.authorization_ref.as_deref(),
            Some("resource-contract")
        );
        let denied = place(
            &[cloud],
            &workload(),
            &PlacementPolicy {
                mode: ExecutionMode::CloudAllowed,
                required_trust_domain: "user-domain".into(),
                now_unix: 100,
                peer_consent: None,
                cloud_consent: Some({
                    let mut raw = CloudConsent {
                        contract_id: "resource-contract".into(),
                        provider: "provider-x".into(),
                        permitted_data_classes: vec![DataClass::Sensitive],
                        purpose: "different".into(),
                        expires_at_unix: 500,
                        permitted_regions: vec!["in".into()],
                        max_retention_seconds: 3600,
                        provider_training: false,
                        terms_sha256: "a".repeat(64),
                        authorization_receipt: String::new(),
                    };
                    raw.authorization_receipt = format!("signed-test-receipt:{}", raw.contract_id);
                    VerifiedCloudConsent::verify(raw, &TestReceiptVerifier).expect("test receipt")
                }),
                required_region: Some("in".into()),
            },
            &verifier(),
            &TestReceiptVerifier,
            &TestPeerConsentVerifier,
        );
        assert_eq!(denied.node_id, None);
    }
}
