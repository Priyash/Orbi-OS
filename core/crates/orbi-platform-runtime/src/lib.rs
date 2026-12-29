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


pub const MAX_BOOT_MEMORY_REGIONS: usize = 256;
pub const MAX_X86_64_PHYSICAL_ADDRESS: u64 = (1u64 << 52) - 1;
pub const KERNEL_HANDOFF_MAGIC: [u8; 8] = *b"ORBIHOF1";
pub const KERNEL_HANDOFF_VERSION: u16 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum MemoryKind {
    Usable = 1, Reserved = 2, Firmware = 3, Mmio = 4,
    AcpiReclaimable = 5, AcpiNvs = 6,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct MemoryRegion {
    pub base: u64,
    pub length: u64,
    pub kind: MemoryKind,
}

impl MemoryRegion {
    pub fn end_exclusive(self) -> Result<u64, RuntimeError> {
        if self.length == 0 { return Err(RuntimeError::InvalidInput); }
        self.base.checked_add(self.length).ok_or(RuntimeError::InvalidInput)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct KernelHandoff {
    pub magic: [u8; 8],
    pub version: u16,
    pub structure_size: u16,
    pub architecture: u32,
    pub memory_map_key: u64,
    pub descriptor_version: u32,
    pub descriptor_size: u32,
    pub kernel_base: u64,
    pub kernel_size: u64,
    pub kernel_entry: u64,
    pub kernel_sha256: [u8; 32],
    pub framebuffer_base: u64,
    pub framebuffer_size: u64,
    pub acpi_rsdp: u64,
    pub memory_region_count: u32,
}

impl KernelHandoff {
    /// Validates the native handoff boundary. The loader must separately authenticate
    /// a signed manifest and calculate the image digest; this structure is not proof
    /// that a signature was checked.
    pub fn validate(&self, regions: &[MemoryRegion]) -> Result<(), RuntimeError> {
        if self.magic != KERNEL_HANDOFF_MAGIC
            || self.version != KERNEL_HANDOFF_VERSION
            || self.structure_size as usize != core::mem::size_of::<Self>()
            || self.architecture != 0x8664
            || self.memory_map_key == 0
            || self.descriptor_version == 0
            || self.descriptor_size < 40
            || self.memory_region_count as usize != regions.len()
            || regions.is_empty()
            || regions.len() > MAX_BOOT_MEMORY_REGIONS
            || self.kernel_size == 0
            || self.kernel_base == 0
        { return Err(RuntimeError::InvalidInput); }

        let kernel_end = self.kernel_base.checked_add(self.kernel_size)
            .ok_or(RuntimeError::InvalidInput)?;
        if self.kernel_entry < self.kernel_base || self.kernel_entry >= kernel_end
            || kernel_end - 1 > MAX_X86_64_PHYSICAL_ADDRESS
            || self.kernel_sha256.iter().all(|byte| *byte == 0)
        { return Err(RuntimeError::IntegrityFailure); }

        let mut previous_end = 0u64;
        let mut kernel_is_usable = false;
        for region in regions {
            let end = region.end_exclusive()?;
            if region.base < previous_end || end - 1 > MAX_X86_64_PHYSICAL_ADDRESS {
                return Err(RuntimeError::InvalidInput);
            }
            if region.kind == MemoryKind::Usable
                && region.base <= self.kernel_base && kernel_end <= end
            { kernel_is_usable = true; }
            previous_end = end;
        }
        if !kernel_is_usable { return Err(RuntimeError::IntegrityFailure); }

        match (self.framebuffer_base, self.framebuffer_size) {
            (0, 0) => {}
            (base, size) if base != 0 && size != 0 => {
                let end = base.checked_add(size).ok_or(RuntimeError::InvalidInput)?;
                if end - 1 > MAX_X86_64_PHYSICAL_ADDRESS {
                    return Err(RuntimeError::InvalidInput);
                }
            }
            _ => return Err(RuntimeError::InvalidInput),
        }
        if self.acpi_rsdp > MAX_X86_64_PHYSICAL_ADDRESS {
            return Err(RuntimeError::InvalidInput);
        }
        Ok(())
    }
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
    fn valid_handoff() -> (KernelHandoff, [MemoryRegion; 2]) {
        let handoff = KernelHandoff {
            magic: KERNEL_HANDOFF_MAGIC, version: KERNEL_HANDOFF_VERSION,
            structure_size: core::mem::size_of::<KernelHandoff>() as u16,
            architecture: 0x8664, memory_map_key: 7, descriptor_version: 1,
            descriptor_size: 48, kernel_base: 0x20_0000, kernel_size: 0x20_000,
            kernel_entry: 0x20_1000, kernel_sha256: [0x5a; 32],
            framebuffer_base: 0x80_0000, framebuffer_size: 0x10_0000,
            acpi_rsdp: 0x90_000, memory_region_count: 2,
        };
        let regions = [
            MemoryRegion { base: 0x10_0000, length: 0x40_0000, kind: MemoryKind::Usable },
            MemoryRegion { base: 0x80_0000, length: 0x10_0000, kind: MemoryKind::Mmio },
        ];
        (handoff, regions)
    }

    #[test]
    fn kernel_handoff_accepts_valid_ordered_map() {
        let (handoff, regions) = valid_handoff();
        assert_eq!(handoff.validate(&regions), Ok(()));
    }

    #[test]
    fn kernel_handoff_rejects_bad_magic_and_abi() {
        let (mut handoff, regions) = valid_handoff();
        handoff.magic = *b"NOTORBI!";
        assert_eq!(handoff.validate(&regions), Err(RuntimeError::InvalidInput));
        handoff.magic = KERNEL_HANDOFF_MAGIC;
        handoff.version += 1;
        assert_eq!(handoff.validate(&regions), Err(RuntimeError::InvalidInput));
    }

    #[test]
    fn kernel_handoff_rejects_entry_outside_image() {
        let (mut handoff, regions) = valid_handoff();
        handoff.kernel_entry = handoff.kernel_base + handoff.kernel_size;
        assert_eq!(handoff.validate(&regions), Err(RuntimeError::IntegrityFailure));
    }

    #[test]
    fn kernel_handoff_rejects_overlapping_and_unsorted_regions() {
        let (handoff, mut regions) = valid_handoff();
        regions[1].base = 0x30_0000;
        assert_eq!(handoff.validate(&regions), Err(RuntimeError::InvalidInput));
    }

    #[test]
    fn kernel_handoff_requires_kernel_in_usable_memory() {
        let (handoff, mut regions) = valid_handoff();
        regions[0].kind = MemoryKind::Reserved;
        assert_eq!(handoff.validate(&regions), Err(RuntimeError::IntegrityFailure));
    }

    #[test]
    fn kernel_handoff_rejects_memory_map_count_mismatch() {
        let (mut handoff, regions) = valid_handoff();
        handoff.memory_region_count = 1;
        assert_eq!(handoff.validate(&regions), Err(RuntimeError::InvalidInput));
    }

    #[test]
    fn kernel_handoff_rejects_overflow_and_bad_framebuffer() {
        let (mut handoff, regions) = valid_handoff();
        handoff.kernel_base = u64::MAX - 8;
        handoff.kernel_size = 64;
        assert_eq!(handoff.validate(&regions), Err(RuntimeError::InvalidInput));
        let (mut handoff, regions) = valid_handoff();
        handoff.framebuffer_base = 0;
        assert_eq!(handoff.validate(&regions), Err(RuntimeError::InvalidInput));
    }

    #[test]
    fn kernel_handoff_rejects_empty_digest() {
        let (mut handoff, regions) = valid_handoff();
        handoff.kernel_sha256 = [0; 32];
        assert_eq!(handoff.validate(&regions), Err(RuntimeError::IntegrityFailure));
    }

}
