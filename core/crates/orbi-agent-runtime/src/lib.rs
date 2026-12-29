//! Deterministic, policy-bounded multi-agent orchestration primitives.
//!
//! This crate admits proposed intent DAGs, constrains agent delegation, gates
//! side effects on verified approvals, and issues generation-bound execution
//! leases. It does not execute models or grant capabilities itself: those are
//! injected platform/Trust Authority boundaries and fail closed by default.
#![forbid(unsafe_code)]

use orbi_intent::{
    ApprovalRequirement, CapabilityNeed, IntentEnvelope, IntentGraph, RequestedOperation,
    SideEffectClass,
};
use orbi_types::DataClass;
use std::collections::{HashMap, HashSet};

pub const MAX_AGENT_ID_BYTES: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentIdentity {
    pub agent_id: String,
    pub parent_agent_id: Option<String>,
    pub depth: u8,
}

#[derive(Debug, Clone)]
pub struct AgentPolicy {
    pub max_agents: usize,
    pub max_children_per_agent: usize,
    pub max_depth: u8,
    pub max_plan_nodes: usize,
    pub max_runtime_seconds: u64,
    pub max_data_class: DataClass,
    pub allowed_operations: Vec<RequestedOperation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdmissionError {
    InvalidIdentity,
    InvalidGraph,
    PlanTooLarge,
    RuntimeLimitExceeded(String),
    DataClassExceeded(String),
    OperationNotAllowed(String),
    CapabilityDenied(String),
}

pub trait CapabilityAuthorizer {
    /// Must consult the live Trust Authority. A local cached allow is not enough.
    fn authorize(
        &self,
        owner_id: &str,
        space_id: &str,
        agent_id: &str,
        capability: &CapabilityNeed,
    ) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeState {
    Blocked,
    Ready,
    AwaitingApproval,
    Running,
    Completed,
    Failed,
    Quarantined,
    Revoked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentLease {
    pub plan_id: String,
    pub node_id: String,
    pub agent_id: String,
    pub generation: u64,
    pub attempt: u32,
    pub deadline_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalReceipt {
    pub approval_id: String,
    pub owner_id: String,
    pub space_id: String,
    pub plan_id: String,
    pub node_id: String,
    pub operation_fingerprint: String,
    pub issued_at_unix: u64,
    pub expires_at_unix: u64,
}

pub trait ApprovalVerifier {
    /// Verifies platform signature, exact operation digest, owner and expiry.
    fn verify(
        &self,
        receipt: &ApprovalReceipt,
        node: &orbi_intent::IntentNode,
        now_unix: u64,
    ) -> bool;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeError {
    UnknownNode,
    NotReady,
    ApprovalNotRequired,
    ApprovalInvalid,
    StaleLease,
    InvalidTransition,
    DelegationDenied,
    AgentLimit,
    ChildLimit,
    DepthLimit,
}

#[derive(Debug, Clone)]
struct NodeRecord {
    state: NodeState,
    generation: u64,
    attempt: u32,
    approval_id: Option<String>,
}

pub struct AgentRuntime {
    pub envelope: IntentEnvelope,
    pub graph: IntentGraph,
    pub root: AgentIdentity,
    policy: AgentPolicy,
    nodes: HashMap<String, NodeRecord>,
    agents: HashMap<String, AgentIdentity>,
    children: HashMap<String, HashSet<String>>,
    agent_capabilities: HashMap<String, Vec<CapabilityNeed>>,
    revoked: bool,
}

impl AgentRuntime {
    pub fn admit<A: CapabilityAuthorizer>(
        root: AgentIdentity,
        envelope: IntentEnvelope,
        graph: IntentGraph,
        policy: AgentPolicy,
        authorizer: &A,
    ) -> Result<Self, AdmissionError> {
        if !valid_id(&root.agent_id) || root.parent_agent_id.is_some() || root.depth != 0 {
            return Err(AdmissionError::InvalidIdentity);
        }
        graph
            .validate_for_intent(&envelope)
            .map_err(|_| AdmissionError::InvalidGraph)?;
        if graph.nodes.len() > policy.max_plan_nodes
            || policy.max_agents == 0
            || policy.max_runtime_seconds == 0
        {
            return Err(AdmissionError::PlanTooLarge);
        }
        let mut nodes = HashMap::new();
        let mut total_runtime = 0_u64;
        let root_capabilities = Vec::new();
        for node in &graph.nodes {
            total_runtime = total_runtime
                .checked_add(node.max_runtime_seconds)
                .ok_or_else(|| AdmissionError::RuntimeLimitExceeded(node.node_id.clone()))?;
            if total_runtime > policy.max_runtime_seconds {
                return Err(AdmissionError::RuntimeLimitExceeded(node.node_id.clone()));
            }
            if data_rank(node.data_class) > data_rank(policy.max_data_class) {
                return Err(AdmissionError::DataClassExceeded(node.node_id.clone()));
            }
            for cap in &node.required_capabilities {
                if !policy.allowed_operations.contains(&cap.operation) {
                    return Err(AdmissionError::OperationNotAllowed(node.node_id.clone()));
                }
                if !authorizer.authorize(
                    &envelope.owner_id,
                    &envelope.space_id,
                    &root.agent_id,
                    cap,
                ) {
                    return Err(AdmissionError::CapabilityDenied(node.node_id.clone()));
                }
            }
            nodes.insert(
                node.node_id.clone(),
                NodeRecord {
                    state: NodeState::Blocked,
                    generation: 0,
                    attempt: 0,
                    approval_id: None,
                },
            );
        }
        let mut runtime = Self {
            envelope,
            graph,
            root: root.clone(),
            policy,
            nodes,
            agents: HashMap::new(),
            children: HashMap::new(),
            agent_capabilities: HashMap::new(),
            revoked: false,
        };
        runtime.agents.insert(root.agent_id.clone(), root);
        runtime
            .children
            .insert(runtime.root.agent_id.clone(), HashSet::new());
        runtime
            .agent_capabilities
            .insert(runtime.root.agent_id.clone(), root_capabilities);
        runtime.refresh_ready();
        Ok(runtime)
    }

    /// Register a delegated child identity. Delegation never inherits capabilities;
    /// every requested child capability is independently authorized here.
    pub fn register_child<A: CapabilityAuthorizer>(
        &mut self,
        parent_id: &str,
        child_id: &str,
        requested_capabilities: &[CapabilityNeed],
        authorizer: &A,
    ) -> Result<AgentIdentity, RuntimeError> {
        if self.revoked || !valid_id(child_id) || self.agents.contains_key(child_id) {
            return Err(RuntimeError::DelegationDenied);
        }
        let parent = self
            .agents
            .get(parent_id)
            .ok_or(RuntimeError::DelegationDenied)?;
        if parent.depth >= self.policy.max_depth {
            return Err(RuntimeError::DepthLimit);
        }
        if self.agents.len() >= self.policy.max_agents {
            return Err(RuntimeError::AgentLimit);
        }
        let siblings = self.children.get(parent_id).map_or(0, HashSet::len);
        if siblings >= self.policy.max_children_per_agent {
            return Err(RuntimeError::ChildLimit);
        }
        for capability in requested_capabilities {
            if !self
                .policy
                .allowed_operations
                .contains(&capability.operation)
                || !authorizer.authorize(
                    &self.envelope.owner_id,
                    &self.envelope.space_id,
                    child_id,
                    capability,
                )
            {
                return Err(RuntimeError::DelegationDenied);
            }
        }
        let child = AgentIdentity {
            agent_id: child_id.to_owned(),
            parent_agent_id: Some(parent_id.to_owned()),
            depth: parent.depth + 1,
        };
        self.agents.insert(child_id.to_owned(), child.clone());
        self.children
            .entry(parent_id.to_owned())
            .or_default()
            .insert(child_id.to_owned());
        self.children.insert(child_id.to_owned(), HashSet::new());
        self.agent_capabilities
            .insert(child_id.to_owned(), requested_capabilities.to_vec());
        Ok(child)
    }

    pub fn approve<V: ApprovalVerifier>(
        &mut self,
        receipt: &ApprovalReceipt,
        now_unix: u64,
        verifier: &V,
    ) -> Result<(), RuntimeError> {
        if self.revoked
            || receipt.owner_id != self.envelope.owner_id
            || receipt.space_id != self.envelope.space_id
            || receipt.plan_id != self.envelope.intent_id
            || receipt.expires_at_unix <= receipt.issued_at_unix
            || now_unix < receipt.issued_at_unix
            || now_unix >= receipt.expires_at_unix
        {
            return Err(RuntimeError::ApprovalInvalid);
        }
        let node = self
            .graph
            .nodes
            .iter()
            .find(|n| n.node_id == receipt.node_id)
            .ok_or(RuntimeError::UnknownNode)?;
        if node.approval != ApprovalRequirement::ExactHumanApproval {
            return Err(RuntimeError::ApprovalNotRequired);
        }
        if !verifier.verify(receipt, node, now_unix) {
            return Err(RuntimeError::ApprovalInvalid);
        }
        let record = self
            .nodes
            .get_mut(&receipt.node_id)
            .ok_or(RuntimeError::UnknownNode)?;
        if record.state != NodeState::AwaitingApproval {
            return Err(RuntimeError::InvalidTransition);
        }
        if receipt.operation_fingerprint.trim().is_empty() || receipt.approval_id.trim().is_empty()
        {
            return Err(RuntimeError::ApprovalInvalid);
        }
        record.approval_id = Some(receipt.approval_id.clone());
        record.state = NodeState::Ready;
        Ok(())
    }

    pub fn claim(
        &mut self,
        node_id: &str,
        agent_id: &str,
        now_unix: u64,
    ) -> Result<AgentLease, RuntimeError> {
        if self.revoked || !self.agents.contains_key(agent_id) {
            return Err(RuntimeError::DelegationDenied);
        }
        let node = self
            .graph
            .nodes
            .iter()
            .find(|n| n.node_id == node_id)
            .ok_or(RuntimeError::UnknownNode)?;
        let scoped = self
            .agent_capabilities
            .get(agent_id)
            .ok_or(RuntimeError::DelegationDenied)?;
        if node
            .required_capabilities
            .iter()
            .any(|required| !scoped.contains(required))
        {
            return Err(RuntimeError::DelegationDenied);
        }
        let record = self
            .nodes
            .get_mut(node_id)
            .ok_or(RuntimeError::UnknownNode)?;
        if record.state != NodeState::Ready {
            return Err(RuntimeError::NotReady);
        }
        record.generation = record
            .generation
            .checked_add(1)
            .ok_or(RuntimeError::InvalidTransition)?;
        record.attempt = record
            .attempt
            .checked_add(1)
            .ok_or(RuntimeError::InvalidTransition)?;
        record.state = NodeState::Running;
        Ok(AgentLease {
            plan_id: self.envelope.intent_id.clone(),
            node_id: node_id.to_owned(),
            agent_id: agent_id.to_owned(),
            generation: record.generation,
            attempt: record.attempt,
            deadline_unix: now_unix.saturating_add(node.max_runtime_seconds),
        })
    }

    pub fn complete(&mut self, lease: &AgentLease) -> Result<(), RuntimeError> {
        let record = self.validate_lease(lease)?;
        record.state = NodeState::Completed;
        self.refresh_ready();
        Ok(())
    }

    pub fn fail(&mut self, lease: &AgentLease) -> Result<(), RuntimeError> {
        let side_effect = self
            .graph
            .nodes
            .iter()
            .find(|n| n.node_id == lease.node_id)
            .ok_or(RuntimeError::UnknownNode)?
            .side_effect;
        let record = self.validate_lease(lease)?;
        record.state = if side_effect == SideEffectClass::NonIdempotentWrite {
            NodeState::Quarantined
        } else {
            NodeState::Failed
        };
        Ok(())
    }

    pub fn revoke(&mut self) {
        self.revoked = true;
        for record in self.nodes.values_mut() {
            if matches!(record.state, NodeState::Running) {
                record.state = NodeState::Quarantined;
            } else if !matches!(
                record.state,
                NodeState::Completed | NodeState::Failed | NodeState::Quarantined
            ) {
                record.state = NodeState::Revoked;
            }
        }
    }

    pub fn state(&self, node_id: &str) -> Option<NodeState> {
        self.nodes.get(node_id).map(|n| n.state)
    }
    pub fn agent_count(&self) -> usize {
        self.agents.len()
    }
    pub fn approval_id(&self, node_id: &str) -> Option<&str> {
        self.nodes
            .get(node_id)
            .and_then(|record| record.approval_id.as_deref())
    }

    fn validate_lease(&mut self, lease: &AgentLease) -> Result<&mut NodeRecord, RuntimeError> {
        if self.revoked
            || lease.plan_id != self.envelope.intent_id
            || !self.agents.contains_key(&lease.agent_id)
        {
            return Err(RuntimeError::StaleLease);
        }
        let record = self
            .nodes
            .get_mut(&lease.node_id)
            .ok_or(RuntimeError::UnknownNode)?;
        if record.state != NodeState::Running
            || record.generation != lease.generation
            || record.attempt != lease.attempt
        {
            return Err(RuntimeError::StaleLease);
        }
        Ok(record)
    }

    fn refresh_ready(&mut self) {
        for node in &self.graph.nodes {
            let ready = self
                .graph
                .dependencies
                .iter()
                .filter(|edge| edge.dependent == node.node_id)
                .all(|edge| {
                    self.nodes
                        .get(&edge.prerequisite)
                        .is_some_and(|r| r.state == NodeState::Completed)
                });
            if ready {
                if let Some(record) = self.nodes.get_mut(&node.node_id) {
                    if record.state == NodeState::Blocked {
                        record.state = if node.approval == ApprovalRequirement::ExactHumanApproval {
                            NodeState::AwaitingApproval
                        } else {
                            NodeState::Ready
                        };
                    }
                }
            }
        }
    }
}

fn valid_id(value: &str) -> bool {
    !value.trim().is_empty()
        && value.len() <= MAX_AGENT_ID_BYTES
        && !value.chars().any(char::is_control)
}

fn data_rank(value: DataClass) -> u8 {
    match value {
        DataClass::Public => 0,
        DataClass::Personal => 1,
        DataClass::Sensitive => 2,
        DataClass::Restricted => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbi_intent::{Dependency, InputModality, IntentNode, SideEffectClass};

    struct Allow;
    impl CapabilityAuthorizer for Allow {
        fn authorize(&self, _: &str, _: &str, _: &str, _: &CapabilityNeed) -> bool {
            true
        }
    }
    struct Deny;
    impl CapabilityAuthorizer for Deny {
        fn authorize(&self, _: &str, _: &str, _: &str, _: &CapabilityNeed) -> bool {
            false
        }
    }
    struct Verify;
    impl ApprovalVerifier for Verify {
        fn verify(&self, _: &ApprovalReceipt, _: &IntentNode, _: u64) -> bool {
            true
        }
    }

    fn node(id: &str, approval: ApprovalRequirement, side_effect: SideEffectClass) -> IntentNode {
        IntentNode {
            node_id: id.into(),
            objective: format!("perform {id}"),
            required_capabilities: vec![],
            data_class: DataClass::Personal,
            max_runtime_seconds: 30,
            side_effect,
            approval,
            downstream_idempotency_key: if side_effect == SideEffectClass::IdempotentWrite {
                Some("idem-1".into())
            } else {
                None
            },
        }
    }
    fn setup() -> AgentRuntime {
        let envelope = IntentEnvelope {
            intent_id: "plan-1".into(),
            space_id: "space-1".into(),
            owner_id: "owner-1".into(),
            objective: "organize my work".into(),
            modality: InputModality::Voice,
            data_class: DataClass::Personal,
            created_at_unix: 100,
            expires_at_unix: Some(1000),
            idempotency_key: "idem-plan".into(),
            constraints: vec![],
        };
        let graph = IntentGraph {
            nodes: vec![
                node(
                    "research",
                    ApprovalRequirement::None,
                    SideEffectClass::ReadOnly,
                ),
                node(
                    "send",
                    ApprovalRequirement::ExactHumanApproval,
                    SideEffectClass::NonIdempotentWrite,
                ),
            ],
            dependencies: vec![Dependency {
                prerequisite: "research".into(),
                dependent: "send".into(),
            }],
        };
        let policy = AgentPolicy {
            max_agents: 4,
            max_children_per_agent: 2,
            max_depth: 2,
            max_plan_nodes: 16,
            max_runtime_seconds: 60,
            max_data_class: DataClass::Personal,
            allowed_operations: vec![],
        };
        AgentRuntime::admit(
            AgentIdentity {
                agent_id: "root".into(),
                parent_agent_id: None,
                depth: 0,
            },
            envelope,
            graph,
            policy,
            &Allow,
        )
        .unwrap()
    }

    #[test]
    fn plan_starts_only_dependency_roots() {
        let runtime = setup();
        assert_eq!(runtime.state("research"), Some(NodeState::Ready));
        assert_eq!(runtime.state("send"), Some(NodeState::Blocked));
    }
    #[test]
    fn completion_unlocks_approval_gate_not_execution() {
        let mut runtime = setup();
        let lease = runtime.claim("research", "root", 101).unwrap();
        runtime.complete(&lease).unwrap();
        assert_eq!(runtime.state("send"), Some(NodeState::AwaitingApproval));
        assert_eq!(
            runtime.claim("send", "root", 102),
            Err(RuntimeError::NotReady)
        );
    }
    #[test]
    fn exact_approval_unlocks_high_impact_action() {
        let mut runtime = setup();
        let lease = runtime.claim("research", "root", 101).unwrap();
        runtime.complete(&lease).unwrap();
        let receipt = ApprovalReceipt {
            approval_id: "approval-1".into(),
            owner_id: "owner-1".into(),
            space_id: "space-1".into(),
            plan_id: "plan-1".into(),
            node_id: "send".into(),
            operation_fingerprint: "sha256:exact-operation".into(),
            issued_at_unix: 102,
            expires_at_unix: 200,
        };
        runtime.approve(&receipt, 103, &Verify).unwrap();
        assert_eq!(runtime.state("send"), Some(NodeState::Ready));
        assert_eq!(runtime.approval_id("send"), Some("approval-1"));
    }
    #[test]
    fn stale_generation_cannot_complete_reclaimed_work() {
        let mut runtime = setup();
        let lease = runtime.claim("research", "root", 101).unwrap();
        runtime.fail(&lease).unwrap();
        assert_eq!(runtime.complete(&lease), Err(RuntimeError::StaleLease));
    }
    #[test]
    fn non_idempotent_failure_is_quarantined() {
        let mut runtime = setup();
        let lease = runtime.claim("research", "root", 101).unwrap();
        runtime.complete(&lease).unwrap();
        let receipt = ApprovalReceipt {
            approval_id: "a".into(),
            owner_id: "owner-1".into(),
            space_id: "space-1".into(),
            plan_id: "plan-1".into(),
            node_id: "send".into(),
            operation_fingerprint: "digest".into(),
            issued_at_unix: 1,
            expires_at_unix: 200,
        };
        runtime.approve(&receipt, 103, &Verify).unwrap();
        let lease = runtime.claim("send", "root", 103).unwrap();
        runtime.fail(&lease).unwrap();
        assert_eq!(runtime.state("send"), Some(NodeState::Quarantined));
    }
    #[test]
    fn delegation_is_bounded_by_depth_children_and_total_agents() {
        let mut runtime = setup();
        runtime
            .register_child("root", "child-a", &[], &Allow)
            .unwrap();
        runtime
            .register_child("root", "child-b", &[], &Allow)
            .unwrap();
        assert_eq!(
            runtime.register_child("root", "child-c", &[], &Allow),
            Err(RuntimeError::ChildLimit)
        );
        runtime
            .register_child("child-a", "grandchild", &[], &Allow)
            .unwrap();
        assert_eq!(
            runtime.register_child("grandchild", "too-deep", &[], &Allow),
            Err(RuntimeError::DepthLimit)
        );
    }
    #[test]
    fn revocation_quarantines_running_work_and_blocks_future_claims() {
        let mut runtime = setup();
        let _lease = runtime.claim("research", "root", 101).unwrap();
        runtime.revoke();
        assert_eq!(runtime.state("research"), Some(NodeState::Quarantined));
        assert_eq!(
            runtime.claim("research", "root", 102),
            Err(RuntimeError::DelegationDenied)
        );
    }
    #[test]
    fn child_gets_only_explicitly_authorized_capabilities() {
        let envelope = IntentEnvelope {
            intent_id: "p2".into(),
            space_id: "s2".into(),
            owner_id: "o2".into(),
            objective: "read a document".into(),
            modality: InputModality::Text,
            data_class: DataClass::Personal,
            created_at_unix: 1,
            expires_at_unix: None,
            idempotency_key: "i2".into(),
            constraints: vec![],
        };
        let capability = CapabilityNeed {
            object_type: "file".into(),
            object_id: "doc-1".into(),
            operation: RequestedOperation::Read,
            purpose: "summarize".into(),
            requested_ttl_seconds: 30,
        };
        let mut work = node("read", ApprovalRequirement::None, SideEffectClass::ReadOnly);
        work.required_capabilities.push(capability.clone());
        let graph = IntentGraph {
            nodes: vec![work],
            dependencies: vec![],
        };
        let policy = AgentPolicy {
            max_agents: 3,
            max_children_per_agent: 2,
            max_depth: 1,
            max_plan_nodes: 4,
            max_runtime_seconds: 60,
            max_data_class: DataClass::Personal,
            allowed_operations: vec![RequestedOperation::Read],
        };
        let mut runtime = AgentRuntime::admit(
            AgentIdentity {
                agent_id: "root2".into(),
                parent_agent_id: None,
                depth: 0,
            },
            envelope,
            graph,
            policy,
            &Allow,
        )
        .unwrap();
        assert_eq!(
            runtime.claim("read", "root2", 2),
            Err(RuntimeError::DelegationDenied)
        );
        runtime
            .register_child("root2", "reader", &[capability], &Allow)
            .unwrap();
        assert!(runtime.claim("read", "reader", 2).is_ok());
    }

    #[test]
    fn admission_fails_when_live_authority_denies() {
        let envelope = IntentEnvelope {
            intent_id: "p".into(),
            space_id: "s".into(),
            owner_id: "o".into(),
            objective: "task".into(),
            modality: InputModality::Text,
            data_class: DataClass::Personal,
            created_at_unix: 1,
            expires_at_unix: None,
            idempotency_key: "i".into(),
            constraints: vec![],
        };
        let mut graph = IntentGraph {
            nodes: vec![node(
                "n",
                ApprovalRequirement::None,
                SideEffectClass::ReadOnly,
            )],
            dependencies: vec![],
        };
        graph.nodes[0].required_capabilities.push(CapabilityNeed {
            object_type: "file".into(),
            object_id: "doc-1".into(),
            operation: RequestedOperation::Read,
            purpose: "summarize".into(),
            requested_ttl_seconds: 30,
        });
        let policy = AgentPolicy {
            max_agents: 2,
            max_children_per_agent: 1,
            max_depth: 1,
            max_plan_nodes: 4,
            max_runtime_seconds: 60,
            max_data_class: DataClass::Personal,
            allowed_operations: vec![RequestedOperation::Read],
        };
        let result = AgentRuntime::admit(
            AgentIdentity {
                agent_id: "root".into(),
                parent_agent_id: None,
                depth: 0,
            },
            envelope,
            graph,
            policy,
            &Deny,
        );
        assert!(matches!(result, Err(AdmissionError::CapabilityDenied(_))));
    }
}
