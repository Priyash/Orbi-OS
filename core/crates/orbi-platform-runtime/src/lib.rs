#![no_std]

//! Platform-neutral contracts for the Orbi native runtime.
//! Platform implementations provide boot, process, storage and IPC adapters.

pub const ABI_VERSION: u16 = 1;
pub const MAX_SERVICE_NAME: usize = 48;
pub const MAX_IPC_FRAME: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BootPhase {
    Reset,
    FirmwareDiscovered,
    MemoryReady,
    StorageReady,
    IpcReady,
    ServicesReady,
    Running,
    Recovery,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuntimeError {
    InvalidTransition,
    InvalidInput,
    CapacityExceeded,
    AdapterUnavailable,
    IoFailure,
    IntegrityFailure,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BootSnapshot {
    pub phase: BootPhase,
    pub generation: u64,
    pub recovery_required: bool,
}

pub struct BootCoordinator {
    snapshot: BootSnapshot,
}

impl BootCoordinator {
    pub const fn new() -> Self {
        Self {
            snapshot: BootSnapshot {
                phase: BootPhase::Reset,
                generation: 0,
                recovery_required: false,
            },
        }
    }

    pub const fn snapshot(&self) -> BootSnapshot {
        self.snapshot
    }

    pub fn advance(&mut self, next: BootPhase) -> Result<BootSnapshot, RuntimeError> {
        let valid = matches!(
            (self.snapshot.phase, next),
            (BootPhase::Reset, BootPhase::FirmwareDiscovered)
                | (BootPhase::FirmwareDiscovered, BootPhase::MemoryReady)
                | (BootPhase::MemoryReady, BootPhase::StorageReady)
                | (BootPhase::StorageReady, BootPhase::IpcReady)
                | (BootPhase::IpcReady, BootPhase::ServicesReady)
                | (BootPhase::ServicesReady, BootPhase::Running)
        );
        if !valid {
            return Err(RuntimeError::InvalidTransition);
        }
        self.snapshot.phase = next;
        self.snapshot.generation = self.snapshot.generation.saturating_add(1);
        Ok(self.snapshot)
    }

    pub fn enter_recovery(&mut self) -> BootSnapshot {
        self.snapshot.phase = BootPhase::Recovery;
        self.snapshot.recovery_required = true;
        self.snapshot.generation = self.snapshot.generation.saturating_add(1);
        self.snapshot
    }
}

impl Default for BootCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ServiceDescriptor {
    pub name: [u8; MAX_SERVICE_NAME],
    pub name_len: u8,
    pub abi: u16,
    pub required: bool,
}

impl ServiceDescriptor {
    pub fn new(name: &[u8], required: bool) -> Result<Self, RuntimeError> {
        if name.is_empty()
            || name.len() > MAX_SERVICE_NAME
            || !name
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-' || *byte == b'_')
        {
            return Err(RuntimeError::InvalidInput);
        }
        let mut bytes = [0u8; MAX_SERVICE_NAME];
        bytes[..name.len()].copy_from_slice(name);
        Ok(Self {
            name: bytes,
            name_len: name.len() as u8,
            abi: ABI_VERSION,
            required,
        })
    }
}

pub trait ProcessAdapter {
    type ProcessId: Copy;

    fn spawn(&mut self, image_id: &[u8], generation: u64) -> Result<Self::ProcessId, RuntimeError>;
    fn terminate(&mut self, process: Self::ProcessId) -> Result<(), RuntimeError>;
}

pub trait StorageAdapter {
    fn read(&mut self, object: &[u8], offset: u64, out: &mut [u8]) -> Result<usize, RuntimeError>;
    fn write_atomic(
        &mut self,
        object: &[u8],
        data: &[u8],
        expected_generation: u64,
    ) -> Result<u64, RuntimeError>;
}

pub trait IpcAdapter {
    fn send(&mut self, endpoint: u32, frame: &[u8]) -> Result<(), RuntimeError>;
    fn receive(&mut self, endpoint: u32, frame: &mut [u8]) -> Result<usize, RuntimeError>;
}

pub trait FirmwareAdapter {
    fn verified_boot(&self) -> Result<bool, RuntimeError>;
    fn random_bytes(&mut self, out: &mut [u8]) -> Result<(), RuntimeError>;
}

pub fn validate_ipc_frame(frame: &[u8]) -> Result<(), RuntimeError> {
    if frame.len() < 8 || frame.len() > MAX_IPC_FRAME {
        return Err(RuntimeError::InvalidInput);
    }
    let declared = u32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]) as usize;
    if declared != frame.len() - 4 {
        return Err(RuntimeError::IntegrityFailure);
    }
    let version = u16::from_le_bytes([frame[4], frame[5]]);
    if version != ABI_VERSION {
        return Err(RuntimeError::InvalidInput);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boot_is_monotonic_and_rejects_skips() {
        let mut boot = BootCoordinator::new();
        assert_eq!(
            boot.advance(BootPhase::Running),
            Err(RuntimeError::InvalidTransition)
        );
        for phase in [
            BootPhase::FirmwareDiscovered,
            BootPhase::MemoryReady,
            BootPhase::StorageReady,
            BootPhase::IpcReady,
            BootPhase::ServicesReady,
            BootPhase::Running,
        ] {
            boot.advance(phase).unwrap();
        }
        assert_eq!(boot.snapshot().phase, BootPhase::Running);
    }

    #[test]
    fn recovery_is_explicit_and_generation_advances() {
        let mut boot = BootCoordinator::new();
        let snapshot = boot.enter_recovery();
        assert!(snapshot.recovery_required);
        assert_eq!(snapshot.phase, BootPhase::Recovery);
        assert_eq!(snapshot.generation, 1);
    }

    #[test]
    fn service_names_are_bounded_and_safe() {
        assert!(ServiceDescriptor::new(b"orbi-notify", true).is_ok());
        assert_eq!(
            ServiceDescriptor::new(b"../escape", true),
            Err(RuntimeError::InvalidInput)
        );
        assert_eq!(
            ServiceDescriptor::new(&[b'a'; 49], true),
            Err(RuntimeError::InvalidInput)
        );
    }

    #[test]
    fn ipc_frame_checks_length_and_abi() {
        let mut frame = [0u8; 8];
        frame[..4].copy_from_slice(&4u32.to_le_bytes());
        frame[4..6].copy_from_slice(&ABI_VERSION.to_le_bytes());
        assert_eq!(validate_ipc_frame(&frame), Ok(()));
        frame[0] = 9;
        assert_eq!(
            validate_ipc_frame(&frame),
            Err(RuntimeError::IntegrityFailure)
        );
    }
}
