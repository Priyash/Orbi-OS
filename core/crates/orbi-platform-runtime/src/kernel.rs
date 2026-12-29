//! Ordered x86_64 kernel bring-up contract.
//!
//! This coordinator prevents the scheduler from being marked ready before the
//! handoff, memory, paging, segmentation, exceptions, interrupt controller and
//! timer stages have completed. Hardware initialization remains adapter work.

use crate::RuntimeError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CpuFeatures {
    pub long_mode: bool,
    pub nx: bool,
    pub sse2: bool,
    pub syscall: bool,
    pub local_apic: bool,
}

pub fn validate_cpu_features(features: CpuFeatures) -> Result<(), RuntimeError> {
    if features.long_mode && features.nx && features.sse2 && features.syscall && features.local_apic
    {
        Ok(())
    } else {
        Err(RuntimeError::AdapterUnavailable)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KernelPhase {
    Reset,
    HandoffValidated,
    FirmwareServicesExited,
    MemoryReady,
    PagingReady,
    SegmentsReady,
    ExceptionsReady,
    InterruptControllerReady,
    TimerReady,
    SchedulerReady,
    Running,
    Recovery,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KernelBootSnapshot {
    pub phase: KernelPhase,
    pub generation: u64,
    pub recovery_required: bool,
}

pub struct KernelBringUp {
    snapshot: KernelBootSnapshot,
}

impl KernelBringUp {
    pub const fn new() -> Self {
        Self {
            snapshot: KernelBootSnapshot {
                phase: KernelPhase::Reset,
                generation: 0,
                recovery_required: false,
            },
        }
    }

    pub const fn snapshot(&self) -> KernelBootSnapshot {
        self.snapshot
    }

    pub fn advance(&mut self, next: KernelPhase) -> Result<KernelBootSnapshot, RuntimeError> {
        let valid = matches!(
            (self.snapshot.phase, next),
            (KernelPhase::Reset, KernelPhase::HandoffValidated)
                | (
                    KernelPhase::HandoffValidated,
                    KernelPhase::FirmwareServicesExited
                )
                | (
                    KernelPhase::FirmwareServicesExited,
                    KernelPhase::MemoryReady
                )
                | (KernelPhase::MemoryReady, KernelPhase::PagingReady)
                | (KernelPhase::PagingReady, KernelPhase::SegmentsReady)
                | (KernelPhase::SegmentsReady, KernelPhase::ExceptionsReady)
                | (
                    KernelPhase::ExceptionsReady,
                    KernelPhase::InterruptControllerReady
                )
                | (
                    KernelPhase::InterruptControllerReady,
                    KernelPhase::TimerReady
                )
                | (KernelPhase::TimerReady, KernelPhase::SchedulerReady)
                | (KernelPhase::SchedulerReady, KernelPhase::Running)
        );
        if !valid || self.snapshot.recovery_required {
            return Err(RuntimeError::InvalidTransition);
        }
        let generation = self
            .snapshot
            .generation
            .checked_add(1)
            .ok_or(RuntimeError::CapacityExceeded)?;
        self.snapshot.phase = next;
        self.snapshot.generation = generation;
        Ok(self.snapshot)
    }

    pub fn enter_recovery(&mut self) -> Result<KernelBootSnapshot, RuntimeError> {
        let generation = self
            .snapshot
            .generation
            .checked_add(1)
            .ok_or(RuntimeError::CapacityExceeded)?;
        self.snapshot.phase = KernelPhase::Recovery;
        self.snapshot.recovery_required = true;
        self.snapshot.generation = generation;
        Ok(self.snapshot)
    }
}

impl Default for KernelBringUp {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn complete_features() -> CpuFeatures {
        CpuFeatures {
            long_mode: true,
            nx: true,
            sse2: true,
            syscall: true,
            local_apic: true,
        }
    }

    #[test]
    fn cpu_requirements_fail_closed_when_a_required_feature_is_missing() {
        assert_eq!(validate_cpu_features(complete_features()), Ok(()));
        let mut unsupported = complete_features();
        unsupported.nx = false;
        assert_eq!(
            validate_cpu_features(unsupported),
            Err(RuntimeError::AdapterUnavailable)
        );
    }

    #[test]
    fn kernel_bring_up_requires_ordered_prerequisites() {
        let mut boot = KernelBringUp::new();
        assert_eq!(
            boot.advance(KernelPhase::Running),
            Err(RuntimeError::InvalidTransition)
        );
        for phase in [
            KernelPhase::HandoffValidated,
            KernelPhase::FirmwareServicesExited,
            KernelPhase::MemoryReady,
            KernelPhase::PagingReady,
            KernelPhase::SegmentsReady,
            KernelPhase::ExceptionsReady,
            KernelPhase::InterruptControllerReady,
            KernelPhase::TimerReady,
            KernelPhase::SchedulerReady,
            KernelPhase::Running,
        ] {
            boot.advance(phase).unwrap();
        }
        assert_eq!(boot.snapshot().phase, KernelPhase::Running);
        assert_eq!(boot.snapshot().generation, 10);
    }

    #[test]
    fn recovery_is_terminal_for_the_current_boot_generation() {
        let mut boot = KernelBringUp::new();
        boot.advance(KernelPhase::HandoffValidated).unwrap();
        let recovery = boot.enter_recovery().unwrap();
        assert_eq!(recovery.phase, KernelPhase::Recovery);
        assert!(recovery.recovery_required);
        assert_eq!(
            boot.advance(KernelPhase::MemoryReady),
            Err(RuntimeError::InvalidTransition)
        );
    }
}
