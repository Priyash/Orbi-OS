//! Shared, dependency-free domain types for Orbi OS services.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataClass {
    Public,
    Personal,
    Sensitive,
    Restricted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionMode {
    Auto,
    LocalOnly,
    CloudAllowed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionLocation {
    OnDevice,
    ApprovedCloud,
    Split,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelProfile {
    pub id: String,
    pub location: ExecutionLocation,
    pub required_memory_mb: u64,
    pub supports_task_class: bool,
    pub provider: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextCapsule {
    pub capsule_id: String,
    pub owner_id: String,
    pub agent_id: String,
    pub purpose: String,
    pub data_class: DataClass,
    pub allowed_sources: Vec<String>,
    pub expires_at_unix: u64,
    pub retention_deadline_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityGrant {
    pub grant_id: String,
    pub agent_id: String,
    pub resource: String,
    pub operation: String,
    pub expires_at_unix: u64,
    pub revoked: bool,
}
