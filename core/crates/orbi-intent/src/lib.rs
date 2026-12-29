//! Modality-neutral intent and task-graph contracts.
//! A language model may propose this graph; only deterministic validation and
//! the Trust Authority can admit it for execution.
#![forbid(unsafe_code)]

use orbi_types::DataClass;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

pub const MAX_INTENT_NODES: usize = 256;
pub const MAX_DEPENDENCIES: usize = 1_024;
pub const MAX_CAPABILITIES_PER_NODE: usize = 32;
pub const MAX_INTENT_CONSTRAINTS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputModality {
    Voice,
    Text,
    Touch,
    Vision,
    ExternalEvent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SideEffectClass {
    ReadOnly,
    Reversible,
    IdempotentWrite,
    NonIdempotentWrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalRequirement {
    None,
    ExactHumanApproval,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestedOperation {
    Read,
    Write,
    Delete,
    Execute,
    ExternalCommunication,
    Purchase,
    Publish,
    AccountSecurityChange,
}

impl RequestedOperation {
    fn requires_exact_approval(self) -> bool {
        matches!(
            self,
            Self::Delete
                | Self::ExternalCommunication
                | Self::Purchase
                | Self::Publish
                | Self::AccountSecurityChange
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentConstraint {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentEnvelope {
    pub intent_id: String,
    pub space_id: String,
    pub owner_id: String,
    pub objective: String,
    pub modality: InputModality,
    pub data_class: DataClass,
    pub created_at_unix: u64,
    pub expires_at_unix: Option<u64>,
    pub idempotency_key: String,
    pub constraints: Vec<IntentConstraint>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityNeed {
    pub object_type: String,
    pub object_id: String,
    pub operation: RequestedOperation,
    pub purpose: String,
    pub requested_ttl_seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentNode {
    pub node_id: String,
    pub objective: String,
    pub required_capabilities: Vec<CapabilityNeed>,
    pub data_class: DataClass,
    pub max_runtime_seconds: u64,
    pub side_effect: SideEffectClass,
    pub approval: ApprovalRequirement,
    /// Required for writes that the downstream system can deduplicate.
    pub downstream_idempotency_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dependency {
    pub prerequisite: String,
    pub dependent: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentGraph {
    pub nodes: Vec<IntentNode>,
    pub dependencies: Vec<Dependency>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphError {
    EmptyGraph,
    EmptyIdentifier,
    EmptyObjective,
    InvalidExpiry,
    InvalidConstraint,
    NodeDataClassExceedsIntent(String),
    DuplicateNode(String),
    UnknownNode(String),
    SelfDependency(String),
    DuplicateDependency(String, String),
    Cycle,
    InvalidRuntime(String),
    InvalidCapability(String),
    NonIdempotentWriteNeedsApproval(String),
    HighImpactOperationNeedsApproval(String),
    IdempotentWriteNeedsKey(String),
    InvalidBounds,
}

impl IntentEnvelope {
    pub fn validate(&self) -> Result<(), GraphError> {
        if !valid_identifier(&self.intent_id, 128)
            || !valid_identifier(&self.space_id, 128)
            || !valid_identifier(&self.owner_id, 128)
            || !valid_identifier(&self.idempotency_key, 256)
        {
            return Err(GraphError::EmptyIdentifier);
        }
        if !valid_text(&self.objective, 4_096) {
            return Err(GraphError::EmptyObjective);
        }
        if self.created_at_unix == 0 || self.constraints.len() > MAX_INTENT_CONSTRAINTS {
            return Err(GraphError::InvalidBounds);
        }
        if self
            .expires_at_unix
            .is_some_and(|expiry| expiry <= self.created_at_unix)
        {
            return Err(GraphError::InvalidExpiry);
        }
        let mut keys = HashSet::new();
        for item in &self.constraints {
            if !valid_identifier(&item.key, 128)
                || !valid_text_allow_empty(&item.value, 1_024)
                || !keys.insert(item.key.as_str())
            {
                return Err(GraphError::InvalidConstraint);
            }
        }
        Ok(())
    }
}

impl IntentGraph {
    /// Validates the graph and ensures no task node asks for a more sensitive
    /// data class than the top-level intent envelope authorises.
    pub fn validate_for_intent(&self, intent: &IntentEnvelope) -> Result<(), GraphError> {
        intent.validate()?;
        self.validate()?;
        for node in &self.nodes {
            if data_class_rank(node.data_class) > data_class_rank(intent.data_class) {
                return Err(GraphError::NodeDataClassExceedsIntent(node.node_id.clone()));
            }
        }
        Ok(())
    }

    /// Validates references, side-effect gates and acyclicity before admission.
    pub fn validate(&self) -> Result<(), GraphError> {
        if self.nodes.is_empty() {
            return Err(GraphError::EmptyGraph);
        }
        if self.nodes.len() > MAX_INTENT_NODES || self.dependencies.len() > MAX_DEPENDENCIES {
            return Err(GraphError::InvalidBounds);
        }
        let mut indices = HashMap::with_capacity(self.nodes.len());
        for (index, node) in self.nodes.iter().enumerate() {
            if !valid_identifier(&node.node_id, 128) {
                return Err(GraphError::EmptyIdentifier);
            }
            if !valid_text(&node.objective, 4_096) {
                return Err(GraphError::EmptyObjective);
            }
            if node.required_capabilities.len() > MAX_CAPABILITIES_PER_NODE {
                return Err(GraphError::InvalidBounds);
            }
            if indices.insert(node.node_id.as_str(), index).is_some() {
                return Err(GraphError::DuplicateNode(node.node_id.clone()));
            }
            if node.max_runtime_seconds == 0 {
                return Err(GraphError::InvalidRuntime(node.node_id.clone()));
            }
            if node.side_effect == SideEffectClass::IdempotentWrite
                && node
                    .downstream_idempotency_key
                    .as_deref()
                    .unwrap_or("")
                    .trim()
                    .is_empty()
            {
                return Err(GraphError::IdempotentWriteNeedsKey(node.node_id.clone()));
            }
            if node.side_effect == SideEffectClass::ReadOnly
                && node.required_capabilities.iter().any(|capability| {
                    matches!(
                        capability.operation,
                        RequestedOperation::Write
                            | RequestedOperation::Delete
                            | RequestedOperation::ExternalCommunication
                            | RequestedOperation::Purchase
                            | RequestedOperation::Publish
                            | RequestedOperation::AccountSecurityChange
                    )
                })
            {
                return Err(GraphError::InvalidCapability(node.node_id.clone()));
            }
            for capability in &node.required_capabilities {
                if !valid_identifier(&capability.object_type, 64)
                    || !valid_object_id(&capability.object_id)
                    || !valid_text(&capability.purpose, 256)
                    || capability.requested_ttl_seconds == 0
                    || capability.requested_ttl_seconds > 86_400
                {
                    return Err(GraphError::InvalidCapability(node.node_id.clone()));
                }
                if capability.operation.requires_exact_approval()
                    && node.approval != ApprovalRequirement::ExactHumanApproval
                {
                    return Err(GraphError::HighImpactOperationNeedsApproval(
                        node.node_id.clone(),
                    ));
                }
            }

            if node.side_effect == SideEffectClass::NonIdempotentWrite
                && node.approval != ApprovalRequirement::ExactHumanApproval
            {
                return Err(GraphError::NonIdempotentWriteNeedsApproval(
                    node.node_id.clone(),
                ));
            }
        }

        let mut indegree = vec![0_usize; self.nodes.len()];
        let mut adjacency = vec![Vec::<usize>::new(); self.nodes.len()];
        let mut seen_edges = HashMap::<(usize, usize), ()>::new();
        for edge in &self.dependencies {
            let from = *indices
                .get(edge.prerequisite.as_str())
                .ok_or_else(|| GraphError::UnknownNode(edge.prerequisite.clone()))?;
            let to = *indices
                .get(edge.dependent.as_str())
                .ok_or_else(|| GraphError::UnknownNode(edge.dependent.clone()))?;
            if from == to {
                return Err(GraphError::SelfDependency(edge.prerequisite.clone()));
            }
            if seen_edges.insert((from, to), ()).is_some() {
                return Err(GraphError::DuplicateDependency(
                    edge.prerequisite.clone(),
                    edge.dependent.clone(),
                ));
            }
            adjacency[from].push(to);
            indegree[to] += 1;
        }

        let mut queue = VecDeque::new();
        for (index, degree) in indegree.iter().enumerate() {
            if *degree == 0 {
                queue.push_back(index);
            }
        }
        let mut visited = 0_usize;
        while let Some(node) = queue.pop_front() {
            visited += 1;
            for dependent in &adjacency[node] {
                indegree[*dependent] -= 1;
                if indegree[*dependent] == 0 {
                    queue.push_back(*dependent);
                }
            }
        }
        if visited != self.nodes.len() {
            return Err(GraphError::Cycle);
        }
        Ok(())
    }
}

fn valid_text(value: &str, max_len: usize) -> bool {
    !value.trim().is_empty() && value.len() <= max_len && !value.chars().any(char::is_control)
}

fn valid_text_allow_empty(value: &str, max_len: usize) -> bool {
    value.len() <= max_len && !value.chars().any(char::is_control)
}

fn valid_identifier(value: &str, max_len: usize) -> bool {
    valid_text(value, max_len)
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || "_-.:".contains(ch))
}

fn valid_object_id(value: &str) -> bool {
    valid_text(value, 256)
        && !value
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
}

fn data_class_rank(class: DataClass) -> u8 {
    match class {
        DataClass::Public => 0,
        DataClass::Personal => 1,
        DataClass::Sensitive => 2,
        DataClass::Restricted => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str) -> IntentNode {
        IntentNode {
            node_id: id.into(),
            objective: format!("perform {id}"),
            required_capabilities: vec![],
            data_class: DataClass::Personal,
            max_runtime_seconds: 30,
            side_effect: SideEffectClass::ReadOnly,
            approval: ApprovalRequirement::None,
            downstream_idempotency_key: None,
        }
    }

    #[test]
    fn accepts_a_valid_dag_and_rejects_cycles() {
        let valid = IntentGraph {
            nodes: vec![node("collect"), node("summarise"), node("present")],
            dependencies: vec![
                Dependency {
                    prerequisite: "collect".into(),
                    dependent: "summarise".into(),
                },
                Dependency {
                    prerequisite: "summarise".into(),
                    dependent: "present".into(),
                },
            ],
        };
        assert_eq!(valid.validate(), Ok(()));
        let cyclic = IntentGraph {
            nodes: vec![node("a"), node("b")],
            dependencies: vec![
                Dependency {
                    prerequisite: "a".into(),
                    dependent: "b".into(),
                },
                Dependency {
                    prerequisite: "b".into(),
                    dependent: "a".into(),
                },
            ],
        };
        assert_eq!(cyclic.validate(), Err(GraphError::Cycle));
    }

    #[test]
    fn non_idempotent_effect_requires_exact_approval() {
        let mut send = node("send-message");
        send.side_effect = SideEffectClass::NonIdempotentWrite;
        let graph = IntentGraph {
            nodes: vec![send.clone()],
            dependencies: vec![],
        };
        assert_eq!(
            graph.validate(),
            Err(GraphError::NonIdempotentWriteNeedsApproval(
                "send-message".into()
            ))
        );
        send.approval = ApprovalRequirement::ExactHumanApproval;
        assert_eq!(
            IntentGraph {
                nodes: vec![send],
                dependencies: vec![]
            }
            .validate(),
            Ok(())
        );
    }

    #[test]
    fn graph_bounds_and_identifier_grammar_are_enforced() {
        let oversized = IntentGraph {
            nodes: (0..=MAX_INTENT_NODES)
                .map(|n| node(&format!("n{n}")))
                .collect(),
            dependencies: vec![],
        };
        assert_eq!(oversized.validate(), Err(GraphError::InvalidBounds));
        let mut bad_node = node("../escape");
        let graph = IntentGraph {
            nodes: vec![bad_node.clone()],
            dependencies: vec![],
        };
        assert_eq!(graph.validate(), Err(GraphError::EmptyIdentifier));
        bad_node.node_id = "valid-node".into();
        bad_node.required_capabilities.push(CapabilityNeed {
            object_type: "file".into(),
            object_id: "../secret".into(),
            operation: RequestedOperation::Read,
            purpose: "read-selected-file".into(),
            requested_ttl_seconds: 30,
        });
        assert_eq!(
            IntentGraph {
                nodes: vec![bad_node],
                dependencies: vec![]
            }
            .validate(),
            Err(GraphError::InvalidCapability("valid-node".into()))
        );
    }

    #[test]
    fn read_only_node_cannot_request_write_capabilities() {
        let mut read = node("read-only-task");
        read.required_capabilities.push(CapabilityNeed {
            object_type: "document".into(),
            object_id: "doc-1".into(),
            operation: RequestedOperation::Write,
            purpose: "update-document".into(),
            requested_ttl_seconds: 30,
        });
        assert_eq!(
            IntentGraph {
                nodes: vec![read],
                dependencies: vec![]
            }
            .validate(),
            Err(GraphError::InvalidCapability("read-only-task".into()))
        );
    }

    #[test]
    fn ambiguous_duplicate_constraints_are_rejected() {
        let intent = IntentEnvelope {
            intent_id: "i1".into(),
            space_id: "s1".into(),
            owner_id: "u1".into(),
            objective: "prepare a summary".into(),
            modality: InputModality::Text,
            data_class: DataClass::Personal,
            created_at_unix: 1,
            expires_at_unix: None,
            idempotency_key: "key-1".into(),
            constraints: vec![
                IntentConstraint {
                    key: "region".into(),
                    value: "in".into(),
                },
                IntentConstraint {
                    key: "region".into(),
                    value: "us".into(),
                },
            ],
        };
        assert_eq!(intent.validate(), Err(GraphError::InvalidConstraint));
    }

    #[test]
    fn intent_graph_cannot_raise_data_class_above_intent_boundary() {
        let intent = IntentEnvelope {
            intent_id: "i1".into(),
            space_id: "s1".into(),
            owner_id: "u1".into(),
            objective: "summarise public information".into(),
            modality: InputModality::Text,
            data_class: DataClass::Public,
            created_at_unix: 10,
            expires_at_unix: Some(100),
            idempotency_key: "intent-1".into(),
            constraints: vec![],
        };
        let graph = IntentGraph {
            nodes: vec![node("summarise")],
            dependencies: vec![],
        };
        assert_eq!(
            graph.validate_for_intent(&intent),
            Err(GraphError::NodeDataClassExceedsIntent("summarise".into()))
        );
    }

    #[test]
    fn external_communication_capability_requires_exact_approval() {
        let mut task = node("send-message");
        task.side_effect = SideEffectClass::NonIdempotentWrite;
        task.required_capabilities.push(CapabilityNeed {
            object_type: "message_draft".into(),
            object_id: "draft-1".into(),
            operation: RequestedOperation::ExternalCommunication,
            purpose: "send user-approved message".into(),
            requested_ttl_seconds: 60,
        });
        assert!(matches!(
            IntentGraph {
                nodes: vec![task.clone()],
                dependencies: vec![]
            }
            .validate(),
            Err(GraphError::HighImpactOperationNeedsApproval(_))
        ));
        task.approval = ApprovalRequirement::ExactHumanApproval;
        assert_eq!(
            IntentGraph {
                nodes: vec![task],
                dependencies: vec![]
            }
            .validate(),
            Ok(())
        );
    }

    #[test]
    fn idempotent_write_requires_a_downstream_key() {
        let mut write = node("write-record");
        write.side_effect = SideEffectClass::IdempotentWrite;
        assert!(matches!(
            IntentGraph {
                nodes: vec![write.clone()],
                dependencies: vec![]
            }
            .validate(),
            Err(GraphError::IdempotentWriteNeedsKey(_))
        ));
        write.downstream_idempotency_key = Some("remote-op-42".into());
        assert_eq!(
            IntentGraph {
                nodes: vec![write],
                dependencies: vec![]
            }
            .validate(),
            Ok(())
        );
    }
}
