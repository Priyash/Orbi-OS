//! Agent task lifecycle and admission primitives. Persistence/worker adapters are future stages.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    Draft,
    Authorized,
    Scheduled,
    Ready,
    Running,
    WaitingForApproval,
    Completed,
    Paused,
    CancelRequested,
    Cancelled,
    Failed,
    Expired,
    Revoked,
    /// Ambiguous worker loss; external side effects must be reconciled before replay.
    Quarantined,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "value")]
pub enum Trigger {
    Once { at_unix: u64 },
    Recurring { interval_seconds: u64 },
    Event { subscription_id: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskSpec {
    pub task_id: String,
    pub owner_id: String,
    pub purpose: String,
    pub trigger: Trigger,
    pub max_runtime_seconds: u64,
    pub max_child_agents: u8,
    pub idempotency_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransitionError {
    InvalidTransition,
}

pub fn transition(state: TaskState, next: TaskState) -> Result<TaskState, TransitionError> {
    use TaskState::*;
    let valid = matches!(
        (state, next),
        (Draft, Authorized)
            | (Authorized, Scheduled)
            | (Scheduled, Ready)
            | (Ready, Running)
            | (Running, WaitingForApproval)
            | (WaitingForApproval, Running)
            | (Running, Completed)
            | (Running, Failed)
            | (Running, Paused)
            | (Paused, Ready)
            | (Scheduled, Paused)
            | (Paused, Scheduled)
            | (Scheduled, CancelRequested)
            | (Ready, CancelRequested)
            | (Running, CancelRequested)
            | (WaitingForApproval, CancelRequested)
            | (CancelRequested, Cancelled)
            | (Scheduled, Expired)
            | (Ready, Expired)
            | (Scheduled, Revoked)
            | (Ready, Revoked)
            | (Running, Revoked)
            | (Running, Quarantined)
    );
    if valid {
        Ok(next)
    } else {
        Err(TransitionError::InvalidTransition)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdmissionFacts {
    pub authorized: bool,
    pub capabilities_valid: bool,
    pub budget_available: bool,
    pub quota_available: bool,
    pub data_policy_satisfied: bool,
    pub executor_trusted: bool,
}

pub fn admit(facts: AdmissionFacts) -> bool {
    facts.authorized
        && facts.capabilities_valid
        && facts.budget_available
        && facts.quota_available
        && facts.data_policy_satisfied
        && facts.executor_trusted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admission_fails_closed() {
        let ok = AdmissionFacts {
            authorized: true,
            capabilities_valid: true,
            budget_available: true,
            quota_available: true,
            data_policy_satisfied: true,
            executor_trusted: true,
        };
        assert!(admit(ok));
        assert!(!admit(AdmissionFacts {
            data_policy_satisfied: false,
            ..ok
        }));
        assert!(!admit(AdmissionFacts {
            executor_trusted: false,
            ..ok
        }));
    }

    #[test]
    fn task_cannot_skip_authorization() {
        assert_eq!(
            transition(TaskState::Draft, TaskState::Running),
            Err(TransitionError::InvalidTransition)
        );
        assert_eq!(
            transition(TaskState::Draft, TaskState::Authorized),
            Ok(TaskState::Authorized)
        );
    }

    #[test]
    fn revocation_is_terminal_for_run_admission() {
        assert_eq!(
            transition(TaskState::Running, TaskState::Revoked),
            Ok(TaskState::Revoked)
        );
    }

    #[test]
    fn quarantined_work_cannot_be_released_by_generic_transition() {
        assert_eq!(
            transition(TaskState::Quarantined, TaskState::Ready),
            Err(TransitionError::InvalidTransition)
        );
        assert_eq!(
            transition(TaskState::Quarantined, TaskState::Completed),
            Err(TransitionError::InvalidTransition)
        );
        assert_eq!(
            transition(TaskState::Quarantined, TaskState::Failed),
            Err(TransitionError::InvalidTransition)
        );
    }
}
