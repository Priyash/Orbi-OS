#![no_std]

//! Platform-neutral contracts for the Orbi native runtime.
//! Platform implementations provide boot, process, storage and IPC adapters.

pub mod boot_security;
pub mod gdt;
pub mod interrupts;
pub mod kernel;
pub mod memory;
pub mod paging;
pub mod services;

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
pub const MAX_KERNEL_IMAGE_BYTES: u64 = 512 * 1024 * 1024;
pub const UEFI_MEMORY_DESCRIPTOR_VERSION: u32 = 1;
pub const KERNEL_HANDOFF_MAGIC: [u8; 8] = *b"ORBIHOF1";
pub const KERNEL_HANDOFF_VERSION: u16 = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum MemoryKind {
    Usable = 1,
    Reserved = 2,
    Firmware = 3,
    Mmio = 4,
    AcpiReclaimable = 5,
    AcpiNvs = 6,
    Loader = 7,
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
        if self.length == 0 {
            return Err(RuntimeError::InvalidInput);
        }
        self.base
            .checked_add(self.length)
            .ok_or(RuntimeError::InvalidInput)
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
    pub memory_map_address: u64,
    pub memory_map_bytes: u64,
    pub stack_base: u64,
    pub stack_bytes: u64,
}

impl KernelHandoff {
    /// Validates the native handoff boundary. The loader must separately authenticate
    /// a signed manifest and calculate the image digest; this structure is not proof
    /// that a signature was checked.
    pub fn verify_kernel_image(&self, image: &[u8]) -> Result<(), RuntimeError> {
        if image.len() as u64 != self.kernel_size || image.len() as u64 > MAX_KERNEL_IMAGE_BYTES {
            return Err(RuntimeError::IntegrityFailure);
        }
        if sha256(image) != self.kernel_sha256 {
            return Err(RuntimeError::IntegrityFailure);
        }
        Ok(())
    }

    pub fn validate(&self, regions: &[MemoryRegion]) -> Result<(), RuntimeError> {
        if self.magic != KERNEL_HANDOFF_MAGIC
            || self.version != KERNEL_HANDOFF_VERSION
            || self.structure_size as usize != core::mem::size_of::<Self>()
            || self.architecture != 0x8664
            || self.memory_map_key == 0
            || self.descriptor_version != UEFI_MEMORY_DESCRIPTOR_VERSION
            || self.descriptor_size < 40
            || self.descriptor_size > 4096
            || self.descriptor_size % 8 != 0
            || self.memory_region_count as usize != regions.len()
            || self.memory_map_address == 0
            || self.memory_map_address % 8 != 0
            || self.memory_map_bytes == 0
            || self.memory_map_bytes > 1024 * 1024
            || self.memory_map_bytes % self.descriptor_size as u64 != 0
            || self.memory_map_bytes / self.descriptor_size as u64
                != self.memory_region_count as u64
            || self.stack_base == 0
            || self.stack_base % 4096 != 0
            || self.stack_bytes < 4096
            || self.stack_bytes > 1024 * 1024
            || self.stack_bytes % 4096 != 0
            || regions.is_empty()
            || regions.len() > MAX_BOOT_MEMORY_REGIONS
            || self.kernel_size == 0
            || self.kernel_size > MAX_KERNEL_IMAGE_BYTES
            || self.kernel_base == 0
        {
            return Err(RuntimeError::InvalidInput);
        }

        let kernel_end = self
            .kernel_base
            .checked_add(self.kernel_size)
            .ok_or(RuntimeError::InvalidInput)?;
        if self.kernel_entry < self.kernel_base
            || self.kernel_entry >= kernel_end
            || kernel_end - 1 > MAX_X86_64_PHYSICAL_ADDRESS
            || self.kernel_sha256.iter().all(|byte| *byte == 0)
        {
            return Err(RuntimeError::IntegrityFailure);
        }

        let map_end = self
            .memory_map_address
            .checked_add(self.memory_map_bytes)
            .filter(|end| *end > self.memory_map_address && *end - 1 <= MAX_X86_64_PHYSICAL_ADDRESS)
            .ok_or(RuntimeError::InvalidInput)?;
        let stack_end = self
            .stack_base
            .checked_add(self.stack_bytes)
            .filter(|end| *end > self.stack_base && *end - 1 <= MAX_X86_64_PHYSICAL_ADDRESS)
            .ok_or(RuntimeError::InvalidInput)?;
        let framebuffer_end = match (self.framebuffer_base, self.framebuffer_size) {
            (0, 0) => None,
            (base, size) if base != 0 && size != 0 => {
                let end = base.checked_add(size).ok_or(RuntimeError::InvalidInput)?;
                if end - 1 > MAX_X86_64_PHYSICAL_ADDRESS {
                    return Err(RuntimeError::InvalidInput);
                }
                Some(end)
            }
            _ => return Err(RuntimeError::InvalidInput),
        };
        let mut previous_end = 0u64;
        let mut kernel_is_loader_owned = false;
        let mut map_is_loader_owned = false;
        let mut stack_is_loader_owned = false;
        let mut framebuffer_is_reserved = framebuffer_end.is_none();
        for region in regions {
            let end = region.end_exclusive()?;
            if region.base < previous_end || end - 1 > MAX_X86_64_PHYSICAL_ADDRESS {
                return Err(RuntimeError::InvalidInput);
            }
            if region.kind == MemoryKind::Loader
                && region.base <= self.memory_map_address
                && map_end <= end
            {
                map_is_loader_owned = true;
            }
            if region.kind == MemoryKind::Loader
                && region.base <= self.stack_base
                && stack_end <= end
            {
                stack_is_loader_owned = true;
            }
            if region.kind == MemoryKind::Loader
                && region.base <= self.kernel_base
                && kernel_end <= end
            {
                kernel_is_loader_owned = true;
            }
            if let Some(framebuffer_end) = framebuffer_end {
                if region.base <= self.framebuffer_base
                    && framebuffer_end <= end
                    && matches!(region.kind, MemoryKind::Mmio | MemoryKind::Reserved)
                {
                    framebuffer_is_reserved = true;
                }
            }
            previous_end = end;
        }
        if !kernel_is_loader_owned
            || !map_is_loader_owned
            || !stack_is_loader_owned
            || !framebuffer_is_reserved
        {
            return Err(RuntimeError::IntegrityFailure);
        }
        if (self.memory_map_address < kernel_end && self.kernel_base < map_end)
            || (self.stack_base < kernel_end && self.kernel_base < stack_end)
            || (self.memory_map_address < stack_end && self.stack_base < map_end)
        {
            return Err(RuntimeError::IntegrityFailure);
        }
        if let Some(framebuffer_end) = framebuffer_end {
            if self.framebuffer_base < kernel_end && self.kernel_base < framebuffer_end {
                return Err(RuntimeError::IntegrityFailure);
            }
        }
        if self.acpi_rsdp > MAX_X86_64_PHYSICAL_ADDRESS {
            return Err(RuntimeError::InvalidInput);
        }
        Ok(())
    }
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Computes SHA-256 without allocation, suitable for bounded boot-time image buffers.
pub fn sha256(input: &[u8]) -> [u8; 32] {
    let mut state = [
        0x6a09e667u32,
        0xbb67ae85,
        0x3c6ef372,
        0xa54ff53a,
        0x510e527f,
        0x9b05688c,
        0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (input.len() as u64).wrapping_mul(8);
    let blocks = input.len() / 64 + 1 + if input.len() % 64 >= 56 { 1 } else { 0 };
    for block_index in 0..blocks {
        let mut block = [0u8; 64];
        let start = block_index * 64;
        let available = input.len().saturating_sub(start).min(64);
        if available != 0 {
            block[..available].copy_from_slice(&input[start..start + available]);
        }
        if start <= input.len() && input.len() < start + 64 {
            block[input.len() - start] = 0x80;
        }
        if block_index + 1 == blocks {
            block[56..64].copy_from_slice(&bit_len.to_be_bytes());
        }
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().take(16).enumerate() {
            let j = i * 4;
            *word = u32::from_be_bytes([block[j], block[j + 1], block[j + 2], block[j + 3]]);
        }
        let mut i = 16;
        while i < 64 {
            let x = w[i - 15];
            let y = w[i - 2];
            let s0 = x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3);
            let s1 = y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
            i += 1;
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for (&round_constant, &word) in SHA256_K.iter().zip(w.iter()) {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(round_constant)
                .wrapping_add(word);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, value) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *slot = slot.wrapping_add(value);
        }
    }
    let mut digest = [0u8; 32];
    for (i, word) in state.iter().enumerate() {
        digest[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    digest
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ServiceState {
    Registered,
    Starting,
    Ready,
    Degraded,
    Stopping,
    Stopped,
    Failed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ServiceRecord {
    pub descriptor: ServiceDescriptor,
    pub owner_id: u64,
    pub state: ServiceState,
    pub generation: u64,
}

/// Fixed-capacity service lifecycle registry for early boot and constrained nodes.
pub struct ServiceRegistry<const N: usize> {
    records: [Option<ServiceRecord>; N],
    len: usize,
}

impl<const N: usize> ServiceRegistry<N> {
    pub const fn new() -> Self {
        Self {
            records: [None; N],
            len: 0,
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn register(
        &mut self,
        descriptor: ServiceDescriptor,
        owner_id: u64,
    ) -> Result<usize, RuntimeError> {
        let name_len = descriptor.name_len as usize;
        if owner_id == 0
            || descriptor.abi != ABI_VERSION
            || name_len == 0
            || name_len > MAX_SERVICE_NAME
            || !descriptor.name[..name_len]
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-' || *byte == b'_')
        {
            return Err(RuntimeError::InvalidInput);
        }
        if self.records[..self.len].iter().flatten().any(|record| {
            record.descriptor.name_len == descriptor.name_len
                && record.descriptor.name[..name_len] == descriptor.name[..name_len]
        }) {
            return Err(RuntimeError::InvalidInput);
        }
        if self.len == N {
            return Err(RuntimeError::CapacityExceeded);
        }
        let index = self.len;
        self.records[index] = Some(ServiceRecord {
            descriptor,
            owner_id,
            state: ServiceState::Registered,
            generation: 0,
        });
        self.len += 1;
        Ok(index)
    }

    pub fn get(&self, index: usize) -> Option<&ServiceRecord> {
        self.records.get(index).and_then(Option::as_ref)
    }

    /// Returns a service record only to the owner that registered it.
    pub fn get_for_owner(&self, owner_id: u64, index: usize) -> Option<&ServiceRecord> {
        self.get(index).filter(|record| record.owner_id == owner_id)
    }

    /// Owner-scoped lifecycle transition for service managers and clients.
    pub fn transition_for_owner(
        &mut self,
        owner_id: u64,
        index: usize,
        next: ServiceState,
        generation: u64,
    ) -> Result<(), RuntimeError> {
        let record = self
            .records
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(RuntimeError::InvalidInput)?;
        if record.owner_id != owner_id {
            return Err(RuntimeError::InvalidInput);
        }
        self.transition(index, next, generation)
    }

    pub fn transition(
        &mut self,
        index: usize,
        next: ServiceState,
        generation: u64,
    ) -> Result<(), RuntimeError> {
        let record = self
            .records
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(RuntimeError::InvalidInput)?;
        let valid = matches!(
            (record.state, next),
            (ServiceState::Registered, ServiceState::Starting)
                | (ServiceState::Starting, ServiceState::Ready)
                | (ServiceState::Starting, ServiceState::Degraded)
                | (ServiceState::Starting, ServiceState::Failed)
                | (ServiceState::Ready, ServiceState::Degraded)
                | (ServiceState::Ready, ServiceState::Stopping)
                | (ServiceState::Degraded, ServiceState::Ready)
                | (ServiceState::Degraded, ServiceState::Stopping)
                | (ServiceState::Degraded, ServiceState::Failed)
                | (ServiceState::Failed, ServiceState::Starting)
                | (ServiceState::Stopping, ServiceState::Stopped)
                | (ServiceState::Stopped, ServiceState::Starting)
        );
        if !valid || generation <= record.generation {
            return Err(RuntimeError::InvalidTransition);
        }
        record.state = next;
        record.generation = generation;
        Ok(())
    }

    pub fn required_services_ready(&self) -> bool {
        self.len != 0
            && self.records[..self.len]
                .iter()
                .flatten()
                .all(|record| !record.descriptor.required || record.state == ServiceState::Ready)
    }

    pub fn required_service_failed(&self) -> bool {
        self.records[..self.len]
            .iter()
            .flatten()
            .any(|record| record.descriptor.required && record.state == ServiceState::Failed)
    }
}

impl<const N: usize> Default for ServiceRegistry<N> {
    fn default() -> Self {
        Self::new()
    }
}

pub use memory::{PageAllocator, PageRange, PAGE_SIZE};

/// Device capabilities are explicit bits supplied by a verified platform adapter.
pub mod capability {
    pub const DISPLAY: u32 = 1 << 0;
    pub const TOUCH: u32 = 1 << 1;
    pub const KEYBOARD: u32 = 1 << 2;
    pub const VOICE: u32 = 1 << 3;
    pub const SECURE_STORAGE: u64 = 1 << 0;
    pub const PROCESS_ISOLATION: u64 = 1 << 1;
    pub const FABRIC_PEER: u64 = 1 << 2;
    pub const VERIFIED_BOOT: u64 = 1 << 3;
    pub const GUEST_RUNTIME: u64 = 1 << 4;
    pub const SIGNED_DEVICE_MANIFESTS: u64 = 1 << 5;
    pub const BACKGROUND_EXECUTION: u64 = 1 << 6;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeviceProfile {
    pub surfaces: u32,
    pub features: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum SystemService {
    Notifications,
    QuickControls,
    PrivacyDashboard,
    PermissionManager,
    Accessibility,
    Multitasking,
    FilesAndSharing,
    BackupRestore,
    DeviceContinuity,
    PowerManager,
    UpdateRecovery,
    AppCompatibility,
    DeviceDiscovery,
    InputAndPeripherals,
    NetworkManager,
    AccountAndIdentity,
    SpatialAndWidgets,
    VoiceAssistant,
    Automation,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ServiceOperation {
    Use,
    Inspect,
    GrantPermission,
    RevokePermission,
    ReadUserFile,
    ShareFile,
    EnrollDevice,
    AdmitDevice,
    InstallUpdate,
}

/// Trust Authority adapter for exact, operation-scoped grants. Production
/// implementations must bind the decision to the authenticated caller, purpose,
/// resource and current revocation epoch; caller-supplied bitsets are not authority.
pub trait ServiceGrantVerifier {
    fn verify(
        &self,
        service: SystemService,
        operation: ServiceOperation,
    ) -> Result<bool, RuntimeError>;
}

pub struct SystemServiceRegistry {
    profile: DeviceProfile,
}

impl SystemServiceRegistry {
    pub const fn new(profile: DeviceProfile) -> Self {
        Self { profile }
    }

    pub const fn available(&self, service: SystemService) -> bool {
        let surfaces = self.profile.surfaces;
        let features = self.profile.features;
        match service {
            SystemService::Notifications
            | SystemService::Accessibility
            | SystemService::PowerManager
            | SystemService::InputAndPeripherals
            | SystemService::NetworkManager
            | SystemService::FilesAndSharing => true,
            SystemService::QuickControls | SystemService::SpatialAndWidgets => {
                surfaces & capability::DISPLAY != 0
            }
            SystemService::PrivacyDashboard
            | SystemService::PermissionManager
            | SystemService::BackupRestore
            | SystemService::AccountAndIdentity => features & capability::SECURE_STORAGE != 0,
            SystemService::Multitasking => features & capability::PROCESS_ISOLATION != 0,
            SystemService::DeviceContinuity => features & capability::FABRIC_PEER != 0,
            SystemService::UpdateRecovery => {
                features & (capability::VERIFIED_BOOT | capability::SECURE_STORAGE)
                    == (capability::VERIFIED_BOOT | capability::SECURE_STORAGE)
            }
            SystemService::AppCompatibility => {
                features & (capability::PROCESS_ISOLATION | capability::GUEST_RUNTIME)
                    == (capability::PROCESS_ISOLATION | capability::GUEST_RUNTIME)
            }
            SystemService::DeviceDiscovery => features & capability::SIGNED_DEVICE_MANIFESTS != 0,
            SystemService::VoiceAssistant => surfaces & capability::VOICE != 0,
            SystemService::Automation => features & capability::BACKGROUND_EXECUTION != 0,
        }
    }

    pub fn authorize<V: ServiceGrantVerifier>(
        &self,
        service: SystemService,
        operation: ServiceOperation,
        verifier: &V,
    ) -> Result<(), RuntimeError> {
        if !self.available(service) {
            return Err(RuntimeError::AdapterUnavailable);
        }
        match operation {
            ServiceOperation::Use | ServiceOperation::Inspect => Ok(()),
            ServiceOperation::GrantPermission | ServiceOperation::RevokePermission
                if matches!(
                    service,
                    SystemService::PermissionManager | SystemService::PrivacyDashboard
                ) =>
            {
                Self::verify_grant(verifier, service, operation)
            }
            ServiceOperation::ReadUserFile | ServiceOperation::ShareFile
                if matches!(service, SystemService::FilesAndSharing) =>
            {
                Self::verify_grant(verifier, service, operation)
            }
            ServiceOperation::EnrollDevice | ServiceOperation::AdmitDevice
                if matches!(
                    service,
                    SystemService::DeviceContinuity | SystemService::DeviceDiscovery
                ) =>
            {
                Self::verify_grant(verifier, service, operation)
            }
            ServiceOperation::InstallUpdate if matches!(service, SystemService::UpdateRecovery) => {
                Self::verify_grant(verifier, service, operation)
            }
            _ => Err(RuntimeError::InvalidInput),
        }
    }

    fn verify_grant<V: ServiceGrantVerifier>(
        verifier: &V,
        service: SystemService,
        operation: ServiceOperation,
    ) -> Result<(), RuntimeError> {
        if verifier.verify(service, operation)? {
            Ok(())
        } else {
            Err(RuntimeError::IntegrityFailure)
        }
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
            magic: KERNEL_HANDOFF_MAGIC,
            version: KERNEL_HANDOFF_VERSION,
            structure_size: core::mem::size_of::<KernelHandoff>() as u16,
            architecture: 0x8664,
            memory_map_key: 7,
            descriptor_version: 1,
            descriptor_size: 48,
            kernel_base: 0x20_0000,
            kernel_size: 0x20_000,
            kernel_entry: 0x20_1000,
            kernel_sha256: [0x5a; 32],
            framebuffer_base: 0x80_0000,
            framebuffer_size: 0x10_0000,
            acpi_rsdp: 0x90_000,
            memory_region_count: 2,
            memory_map_address: 0x30_0000,
            memory_map_bytes: 96,
            stack_base: 0x40_0000,
            stack_bytes: 0x10_000,
        };
        let regions = [
            MemoryRegion {
                base: 0x10_0000,
                length: 0x40_0000,
                kind: MemoryKind::Loader,
            },
            MemoryRegion {
                base: 0x80_0000,
                length: 0x10_0000,
                kind: MemoryKind::Mmio,
            },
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
        assert_eq!(
            handoff.validate(&regions),
            Err(RuntimeError::IntegrityFailure)
        );
    }

    #[test]
    fn kernel_handoff_rejects_unbounded_map_and_stack_metadata() {
        let (mut handoff, regions) = valid_handoff();
        handoff.memory_map_address = 0;
        assert_eq!(handoff.validate(&regions), Err(RuntimeError::InvalidInput));

        let (mut handoff, regions) = valid_handoff();
        handoff.memory_map_bytes = 95;
        assert_eq!(handoff.validate(&regions), Err(RuntimeError::InvalidInput));

        let (mut handoff, regions) = valid_handoff();
        handoff.descriptor_size = 41;
        assert_eq!(handoff.validate(&regions), Err(RuntimeError::InvalidInput));

        let (mut handoff, regions) = valid_handoff();
        handoff.stack_base = 0x50_0000;
        assert_eq!(
            handoff.validate(&regions),
            Err(RuntimeError::IntegrityFailure)
        );
    }

    #[test]
    fn kernel_handoff_rejects_map_or_stack_aliasing_kernel_memory() {
        let (mut handoff, regions) = valid_handoff();
        handoff.memory_map_address = 0x21_0000;
        assert_eq!(
            handoff.validate(&regions),
            Err(RuntimeError::IntegrityFailure)
        );

        let (mut handoff, regions) = valid_handoff();
        handoff.stack_base = 0x21_0000;
        assert_eq!(
            handoff.validate(&regions),
            Err(RuntimeError::IntegrityFailure)
        );
    }

    #[test]
    fn kernel_handoff_rejects_overlapping_and_unsorted_regions() {
        let (handoff, mut regions) = valid_handoff();
        regions[1].base = 0x30_0000;
        assert_eq!(handoff.validate(&regions), Err(RuntimeError::InvalidInput));
    }

    #[test]
    fn kernel_handoff_requires_kernel_in_loader_owned_memory() {
        let (handoff, mut regions) = valid_handoff();
        regions[0].kind = MemoryKind::Reserved;
        assert_eq!(
            handoff.validate(&regions),
            Err(RuntimeError::IntegrityFailure)
        );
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
        assert_eq!(
            handoff.validate(&regions),
            Err(RuntimeError::IntegrityFailure)
        );
    }

    #[test]
    fn sha256_matches_standard_vectors() {
        assert_eq!(
            sha256(b"").as_slice(),
            &[
                0xe3, 0xb0, 0xc4, 0x42, 0x98, 0xfc, 0x1c, 0x14, 0x9a, 0xfb, 0xf4, 0xc8, 0x99, 0x6f,
                0xb9, 0x24, 0x27, 0xae, 0x41, 0xe4, 0x64, 0x9b, 0x93, 0x4c, 0xa4, 0x95, 0x99, 0x1b,
                0x78, 0x52, 0xb8, 0x55
            ]
        );
        assert_eq!(
            sha256(b"abc").as_slice(),
            &[
                0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae,
                0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61,
                0xf2, 0x00, 0x15, 0xad
            ]
        );
    }

    #[test]
    fn kernel_handoff_verifies_image_length_and_digest() {
        let image = [0x42u8; 3];
        let mut handoff = KernelHandoff {
            magic: KERNEL_HANDOFF_MAGIC,
            version: KERNEL_HANDOFF_VERSION,
            structure_size: core::mem::size_of::<KernelHandoff>() as u16,
            architecture: 0x8664,
            memory_map_key: 1,
            descriptor_version: 1,
            descriptor_size: 48,
            kernel_base: 0x20_0000,
            kernel_size: 3,
            kernel_entry: 0x20_0000,
            kernel_sha256: sha256(&image),
            framebuffer_base: 0,
            framebuffer_size: 0,
            acpi_rsdp: 0,
            memory_region_count: 1,
            memory_map_address: 0x30_0000,
            memory_map_bytes: 48,
            stack_base: 0x40_0000,
            stack_bytes: 0x10_000,
        };
        assert_eq!(handoff.verify_kernel_image(&image), Ok(()));
        handoff.kernel_sha256[0] ^= 1;
        assert_eq!(
            handoff.verify_kernel_image(&image),
            Err(RuntimeError::IntegrityFailure)
        );
        assert_eq!(
            handoff.verify_kernel_image(&image[..2]),
            Err(RuntimeError::IntegrityFailure)
        );
    }

    #[test]
    fn service_registry_enforces_capacity_identity_and_unique_names() {
        let mut registry = ServiceRegistry::<1>::new();
        let descriptor = ServiceDescriptor::new(b"orbi-notify", true).unwrap();
        assert_eq!(registry.register(descriptor, 1), Ok(0));
        assert_eq!(
            registry.register(descriptor, 2),
            Err(RuntimeError::InvalidInput)
        );
        assert_eq!(
            registry.register(ServiceDescriptor::new(b"orbi-files", false).unwrap(), 3),
            Err(RuntimeError::CapacityExceeded)
        );
        assert_eq!(
            registry.register(ServiceDescriptor::new(b"orbi-files", false).unwrap(), 0),
            Err(RuntimeError::InvalidInput)
        );
    }

    #[test]
    fn required_service_gates_runtime_readiness() {
        let mut registry = ServiceRegistry::<2>::new();
        let required = registry
            .register(ServiceDescriptor::new(b"orbi-trust", true).unwrap(), 10)
            .unwrap();
        let optional = registry
            .register(ServiceDescriptor::new(b"orbi-widgets", false).unwrap(), 11)
            .unwrap();
        assert!(!registry.required_services_ready());
        registry
            .transition(required, ServiceState::Starting, 1)
            .unwrap();
        registry
            .transition(required, ServiceState::Ready, 2)
            .unwrap();
        registry
            .transition(optional, ServiceState::Starting, 1)
            .unwrap();
        registry
            .transition(optional, ServiceState::Failed, 2)
            .unwrap();
        assert!(registry.required_services_ready());
        assert!(!registry.required_service_failed());
    }

    #[test]
    fn service_registry_rejects_stale_generations_and_invalid_transitions() {
        let mut registry = ServiceRegistry::<1>::new();
        let index = registry
            .register(ServiceDescriptor::new(b"orbi-files", true).unwrap(), 7)
            .unwrap();
        assert_eq!(
            registry.transition(index, ServiceState::Ready, 1),
            Err(RuntimeError::InvalidTransition)
        );
        registry
            .transition(index, ServiceState::Starting, 2)
            .unwrap();
        assert_eq!(
            registry.transition(index, ServiceState::Ready, 2),
            Err(RuntimeError::InvalidTransition)
        );
        registry.transition(index, ServiceState::Ready, 3).unwrap();
        registry
            .transition(index, ServiceState::Stopping, 4)
            .unwrap();
        registry
            .transition(index, ServiceState::Stopped, 5)
            .unwrap();
        registry
            .transition(index, ServiceState::Starting, 6)
            .unwrap();
        assert_eq!(registry.get(index).unwrap().generation, 6);
    }

    #[test]
    fn required_service_failure_is_reported() {
        let mut registry = ServiceRegistry::<1>::new();
        let index = registry
            .register(ServiceDescriptor::new(b"orbi-trust", true).unwrap(), 9)
            .unwrap();
        registry
            .transition(index, ServiceState::Starting, 1)
            .unwrap();
        registry.transition(index, ServiceState::Failed, 2).unwrap();
        assert!(!registry.required_services_ready());
        assert!(registry.required_service_failed());
    }

    #[test]
    fn kernel_handoff_requires_framebuffer_in_reserved_or_mmio_region() {
        let (mut handoff, regions) = valid_handoff();
        handoff.framebuffer_base = 0x70_0000;
        assert_eq!(
            handoff.validate(&regions),
            Err(RuntimeError::IntegrityFailure)
        );
    }

    #[test]
    fn kernel_handoff_rejects_unsupported_descriptor_version() {
        let (mut handoff, regions) = valid_handoff();
        handoff.descriptor_version = 2;
        assert_eq!(handoff.validate(&regions), Err(RuntimeError::InvalidInput));
    }

    #[test]
    fn kernel_handoff_rejects_kernel_image_over_limit() {
        let (mut handoff, regions) = valid_handoff();
        handoff.kernel_size = MAX_KERNEL_IMAGE_BYTES + 1;
        assert_eq!(handoff.validate(&regions), Err(RuntimeError::InvalidInput));
    }

    #[test]
    fn service_registry_enforces_owner_scoped_access() {
        let mut registry = ServiceRegistry::<1>::new();
        let index = registry
            .register(ServiceDescriptor::new(b"orbi-files", true).unwrap(), 42)
            .unwrap();
        assert!(registry.get_for_owner(41, index).is_none());
        assert_eq!(
            registry.transition_for_owner(41, index, ServiceState::Starting, 1),
            Err(RuntimeError::InvalidInput)
        );
        registry
            .transition_for_owner(42, index, ServiceState::Starting, 1)
            .unwrap();
        assert_eq!(
            registry.get_for_owner(42, index).unwrap().state,
            ServiceState::Starting
        );
    }

    #[test]
    fn empty_service_registry_is_not_ready() {
        let registry = ServiceRegistry::<4>::new();
        assert!(!registry.required_services_ready());
    }

    #[test]
    fn sha256_handles_padding_and_multi_block_boundaries() {
        assert_eq!(
            sha256(&[b'a'; 56]).as_slice(),
            &[
                0xb3, 0x54, 0x39, 0xa4, 0xac, 0x6f, 0x09, 0x48, 0xb6, 0xd6, 0xf9, 0xe3, 0xc6, 0xaf,
                0x0f, 0x5f, 0x59, 0x0c, 0xe2, 0x0f, 0x1b, 0xde, 0x70, 0x90, 0xef, 0x79, 0x70, 0x68,
                0x6e, 0xc6, 0x73, 0x8a
            ]
        );
        assert_eq!(
            sha256(&[b'a'; 64]).as_slice(),
            &[
                0xff, 0xe0, 0x54, 0xfe, 0x7a, 0xe0, 0xcb, 0x6d, 0xc6, 0x5c, 0x3a, 0xf9, 0xb6, 0x1d,
                0x52, 0x09, 0xf4, 0x39, 0x85, 0x1d, 0xb4, 0x3d, 0x0b, 0xa5, 0x99, 0x73, 0x37, 0xdf,
                0x15, 0x46, 0x68, 0xeb
            ]
        );
        assert_eq!(
            sha256(&[b'a'; 1000]).as_slice(),
            &[
                0x41, 0xed, 0xec, 0xe4, 0x2d, 0x63, 0xe8, 0xd9, 0xbf, 0x51, 0x5a, 0x9b, 0xa6, 0x93,
                0x2e, 0x1c, 0x20, 0xcb, 0xc9, 0xf5, 0xa5, 0xd1, 0x34, 0x64, 0x5a, 0xdb, 0x5d, 0xb1,
                0xb9, 0x73, 0x7e, 0xa3
            ]
        );
    }

    #[test]
    fn service_registry_degrades_headless_without_fabricating_features() {
        let profile = DeviceProfile {
            surfaces: 0,
            features: 0,
        };
        let registry = SystemServiceRegistry::new(profile);
        assert!(registry.available(SystemService::Notifications));
        assert!(registry.available(SystemService::Accessibility));
        assert!(!registry.available(SystemService::QuickControls));
        assert!(!registry.available(SystemService::BackupRestore));
        assert!(!registry.available(SystemService::DeviceContinuity));
        assert!(!registry.available(SystemService::UpdateRecovery));
    }

    #[test]
    fn service_registry_requires_all_security_features() {
        let profile = DeviceProfile {
            surfaces: capability::DISPLAY,
            features: capability::SECURE_STORAGE,
        };
        let registry = SystemServiceRegistry::new(profile);
        assert!(registry.available(SystemService::BackupRestore));
        assert!(!registry.available(SystemService::UpdateRecovery));
    }

    struct TestGrantVerifier {
        allowed: bool,
    }

    impl ServiceGrantVerifier for TestGrantVerifier {
        fn verify(
            &self,
            _service: SystemService,
            _operation: ServiceOperation,
        ) -> Result<bool, RuntimeError> {
            Ok(self.allowed)
        }
    }

    #[test]
    fn sensitive_service_operations_require_trusted_exact_grant_verification() {
        let profile = DeviceProfile {
            surfaces: capability::DISPLAY,
            features: capability::SECURE_STORAGE | capability::VERIFIED_BOOT,
        };
        let registry = SystemServiceRegistry::new(profile);
        let denied = TestGrantVerifier { allowed: false };
        let allowed = TestGrantVerifier { allowed: true };
        assert_eq!(
            registry.authorize(
                SystemService::PermissionManager,
                ServiceOperation::GrantPermission,
                &denied
            ),
            Err(RuntimeError::IntegrityFailure)
        );
        assert_eq!(
            registry.authorize(
                SystemService::PermissionManager,
                ServiceOperation::GrantPermission,
                &allowed
            ),
            Ok(())
        );
        assert_eq!(
            registry.authorize(
                SystemService::PermissionManager,
                ServiceOperation::InstallUpdate,
                &allowed
            ),
            Err(RuntimeError::InvalidInput)
        );
    }

    #[test]
    fn service_registry_rejects_unavailable_service_before_grant_verification() {
        let registry = SystemServiceRegistry::new(DeviceProfile {
            surfaces: 0,
            features: 0,
        });
        let allowed = TestGrantVerifier { allowed: true };
        assert_eq!(
            registry.authorize(
                SystemService::DeviceContinuity,
                ServiceOperation::EnrollDevice,
                &allowed
            ),
            Err(RuntimeError::AdapterUnavailable)
        );
    }
}
