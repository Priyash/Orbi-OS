//! Fixed-capacity native contracts for Orbi OS user-facing core services.
//!
//! These structures are allocation-free policy and lifecycle primitives. Platform
//! daemons must supply trusted monotonic time, persistent storage, input mediation,
//! and a Trust Authority-backed grant verifier.

use crate::{sha256, RuntimeError};

pub const MAX_NOTIFICATION_TITLE: usize = 64;
pub const MAX_NOTIFICATION_BODY: usize = 256;
pub const MAX_NOTIFICATIONS_PER_OWNER: usize = 32;
pub const MAX_QUIET_OWNERS: usize = 64;
pub const MAX_PRIVACY_GRANT_LIFETIME_NS: u64 = 30 * 24 * 60 * 60 * 1_000_000_000;
pub const MAX_ACCESSIBILITY_PAYLOAD: u16 = 4096;
pub const MAX_RELATIVE_PATH_BYTES: usize = 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
#[repr(u8)]
pub enum NotificationPriority {
    Low = 0,
    Normal = 1,
    High = 2,
    Critical = 3,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Notification {
    pub id: u64,
    pub owner: u64,
    pub priority: NotificationPriority,
    pub created_at_ns: u64,
    title: [u8; MAX_NOTIFICATION_TITLE],
    title_len: u8,
    body: [u8; MAX_NOTIFICATION_BODY],
    body_len: u16,
}

impl Notification {
    pub fn new(
        id: u64,
        owner: u64,
        priority: NotificationPriority,
        created_at_ns: u64,
        title: &str,
        body: &str,
    ) -> Result<Self, RuntimeError> {
        if id == 0
            || owner == 0
            || title.is_empty()
            || title.len() > MAX_NOTIFICATION_TITLE
            || body.len() > MAX_NOTIFICATION_BODY
            || created_at_ns == 0
        {
            return Err(RuntimeError::InvalidInput);
        }
        let mut title_bytes = [0u8; MAX_NOTIFICATION_TITLE];
        let mut body_bytes = [0u8; MAX_NOTIFICATION_BODY];
        title_bytes[..title.len()].copy_from_slice(title.as_bytes());
        body_bytes[..body.len()].copy_from_slice(body.as_bytes());
        Ok(Self {
            id,
            owner,
            priority,
            created_at_ns,
            title: title_bytes,
            title_len: title.len() as u8,
            body: body_bytes,
            body_len: body.len() as u16,
        })
    }

    pub fn title(&self) -> &str {
        core::str::from_utf8(&self.title[..self.title_len as usize]).unwrap_or("")
    }

    pub fn body(&self) -> &str {
        core::str::from_utf8(&self.body[..self.body_len as usize]).unwrap_or("")
    }
}

/// Owner-scoped notification retention with bounded capacity and quiet-mode policy.
pub struct NotificationCenter<const N: usize> {
    items: [Option<Notification>; N],
    quiet_owners: [Option<u64>; MAX_QUIET_OWNERS],
}

impl<const N: usize> NotificationCenter<N> {
    pub const fn new() -> Self {
        Self {
            items: [None; N],
            quiet_owners: [None; MAX_QUIET_OWNERS],
        }
    }

    pub fn publish(&mut self, notification: Notification) -> Result<(), RuntimeError> {
        if self
            .items
            .iter()
            .flatten()
            .any(|item| item.id == notification.id)
        {
            return Err(RuntimeError::InvalidInput);
        }
        let mut owner_count = 0usize;
        let mut victim: Option<usize> = None;
        for (index, item) in self.items.iter().enumerate() {
            if let Some(existing) = item {
                if existing.owner == notification.owner {
                    owner_count += 1;
                    let replace = match victim {
                        None => true,
                        Some(current) => {
                            let candidate =
                                self.items[current].ok_or(RuntimeError::InvalidTransition)?;
                            (existing.priority, existing.created_at_ns)
                                < (candidate.priority, candidate.created_at_ns)
                        }
                    };
                    if replace {
                        victim = Some(index);
                    }
                }
            }
        }
        let free_slot = self.items.iter().position(Option::is_none);
        if owner_count >= MAX_NOTIFICATIONS_PER_OWNER || free_slot.is_none() {
            let index = victim.ok_or(RuntimeError::CapacityExceeded)?;
            let existing = self.items[index].ok_or(RuntimeError::InvalidTransition)?;
            if notification.priority < existing.priority {
                return Err(RuntimeError::CapacityExceeded);
            }
            self.items[index] = Some(notification);
            return Ok(());
        }
        let index = free_slot.ok_or(RuntimeError::CapacityExceeded)?;
        self.items[index] = Some(notification);
        Ok(())
    }

    /// Returns notifications in priority-descending, oldest-first order.
    /// Ranking is computed over the fixed-capacity store without allocating.
    pub fn get_for_owner(&self, owner: u64, slot: usize) -> Option<&Notification> {
        if owner == 0 {
            return None;
        }
        for candidate in self.items.iter().flatten() {
            if candidate.owner != owner {
                continue;
            }
            let rank = self
                .items
                .iter()
                .flatten()
                .filter(|other| {
                    other.owner == owner
                        && (other.priority > candidate.priority
                            || (other.priority == candidate.priority
                                && (other.created_at_ns < candidate.created_at_ns
                                    || (other.created_at_ns == candidate.created_at_ns
                                        && other.id < candidate.id))))
                })
                .count();
            if rank == slot {
                return Some(candidate);
            }
        }
        None
    }

    pub fn dismiss(&mut self, owner: u64, notification_id: u64) -> bool {
        if owner == 0 || notification_id == 0 {
            return false;
        }
        if let Some(index) = self.items.iter().position(|item| {
            item.is_some_and(|entry| entry.owner == owner && entry.id == notification_id)
        }) {
            self.items[index] = None;
            true
        } else {
            false
        }
    }

    pub fn set_quiet_mode<V: NotificationPolicyVerifier>(
        &mut self,
        owner: u64,
        enabled: bool,
        verifier: &V,
    ) -> Result<(), RuntimeError> {
        if owner == 0 || !verifier.verify_quiet_mode(owner, enabled)? {
            return Err(RuntimeError::IntegrityFailure);
        }
        if enabled {
            if self.quiet_owners.contains(&Some(owner)) {
                return Ok(());
            }
            let slot = self
                .quiet_owners
                .iter_mut()
                .find(|entry| entry.is_none())
                .ok_or(RuntimeError::CapacityExceeded)?;
            *slot = Some(owner);
        } else if let Some(slot) = self
            .quiet_owners
            .iter_mut()
            .find(|entry| **entry == Some(owner))
        {
            *slot = None;
        }
        Ok(())
    }

    pub fn quiet_mode_enabled(&self, owner: u64) -> bool {
        owner != 0 && self.quiet_owners.contains(&Some(owner))
    }

    pub fn interruption_allowed(&self, owner: u64, priority: NotificationPriority) -> bool {
        !self.quiet_mode_enabled(owner) || priority == NotificationPriority::Critical
    }
}

/// Trust Authority adapter for owner-bound quiet-mode changes.
pub trait NotificationPolicyVerifier {
    fn verify_quiet_mode(&self, owner: u64, enabled: bool) -> Result<bool, RuntimeError>;
}

impl<const N: usize> Default for NotificationCenter<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum SensitiveCapability {
    Camera,
    Microphone,
    Location,
    Contacts,
    FilesRead,
    FilesWrite,
    NetworkLocal,
    NetworkInternet,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PrivacyGrant {
    pub subject: u64,
    pub capability: SensitiveCapability,
    pub purpose_sha256: [u8; 32],
    pub expires_at_ns: u64,
    pub one_shot: bool,
}

impl PrivacyGrant {
    pub fn for_purpose(
        subject: u64,
        capability: SensitiveCapability,
        purpose: &str,
        expires_at_ns: u64,
        one_shot: bool,
    ) -> Result<Self, RuntimeError> {
        if subject == 0 || purpose.is_empty() || purpose.len() > 240 || expires_at_ns == 0 {
            return Err(RuntimeError::InvalidInput);
        }
        Ok(Self {
            subject,
            capability,
            purpose_sha256: sha256(purpose.as_bytes()),
            expires_at_ns,
            one_shot,
        })
    }
}

/// Trust Authority adapter for exact privacy grant, access and revocation requests.
pub trait PrivacyAuthority {
    fn verify_grant(&self, grant: &PrivacyGrant, now_ns: u64) -> Result<bool, RuntimeError>;
    fn verify_access(
        &self,
        subject: u64,
        capability: SensitiveCapability,
        purpose_sha256: [u8; 32],
        now_ns: u64,
    ) -> Result<bool, RuntimeError>;
    fn verify_revoke(
        &self,
        subject: u64,
        capability: SensitiveCapability,
    ) -> Result<bool, RuntimeError>;
}

/// Bounded, purpose-bound privacy grants. The supplied time must come from the
/// trusted platform clock, never from an untrusted application request.
pub struct PrivacyCenter<const N: usize> {
    grants: [Option<PrivacyGrant>; N],
}

impl<const N: usize> PrivacyCenter<N> {
    pub const fn new() -> Self {
        Self { grants: [None; N] }
    }

    pub fn grant<V: PrivacyAuthority>(
        &mut self,
        grant: PrivacyGrant,
        now_ns: u64,
        authority: &V,
    ) -> Result<(), RuntimeError> {
        if !authority.verify_grant(&grant, now_ns)? {
            return Err(RuntimeError::IntegrityFailure);
        }
        if grant.subject == 0
            || grant.purpose_sha256.iter().all(|byte| *byte == 0)
            || grant.expires_at_ns <= now_ns
            || grant.expires_at_ns - now_ns > MAX_PRIVACY_GRANT_LIFETIME_NS
        {
            return Err(RuntimeError::InvalidInput);
        }
        if let Some(slot) = self.grants.iter_mut().find(|entry| {
            entry.is_some_and(|existing| {
                existing.subject == grant.subject
                    && existing.capability == grant.capability
                    && existing.purpose_sha256 == grant.purpose_sha256
            })
        }) {
            *slot = Some(grant);
            return Ok(());
        }
        let slot = self
            .grants
            .iter_mut()
            .find(|entry| entry.is_none())
            .ok_or(RuntimeError::CapacityExceeded)?;
        *slot = Some(grant);
        Ok(())
    }

    pub fn authorize<V: PrivacyAuthority>(
        &mut self,
        subject: u64,
        capability: SensitiveCapability,
        purpose_sha256: [u8; 32],
        now_ns: u64,
        authority: &V,
    ) -> Result<bool, RuntimeError> {
        if subject == 0 || purpose_sha256.iter().all(|byte| *byte == 0) {
            return Ok(false);
        }
        if !authority.verify_access(subject, capability, purpose_sha256, now_ns)? {
            return Ok(false);
        }
        let index = self.grants.iter().position(|entry| {
            entry.is_some_and(|grant| {
                grant.subject == subject
                    && grant.capability == capability
                    && grant.purpose_sha256 == purpose_sha256
            })
        });
        let Some(index) = index else {
            return Ok(false);
        };
        let Some(grant) = self.grants[index] else {
            return Ok(false);
        };
        if grant.expires_at_ns <= now_ns {
            self.grants[index] = None;
            return Ok(false);
        }
        if grant.one_shot {
            self.grants[index] = None;
        }
        Ok(true)
    }

    pub fn revoke<V: PrivacyAuthority>(
        &mut self,
        subject: u64,
        capability: SensitiveCapability,
        authority: &V,
    ) -> Result<bool, RuntimeError> {
        if subject == 0 || !authority.verify_revoke(subject, capability)? {
            return Err(RuntimeError::IntegrityFailure);
        }
        let mut removed = false;
        for entry in &mut self.grants {
            if entry.is_some_and(|grant| grant.subject == subject && grant.capability == capability)
            {
                *entry = None;
                removed = true;
            }
        }
        Ok(removed)
    }

    pub fn active_grant_count(&self) -> usize {
        self.grants.iter().filter(|entry| entry.is_some()).count()
    }
}

impl<const N: usize> Default for PrivacyCenter<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Surface {
    pub id: u64,
    pub owner: u64,
    pub z_order: u64,
    pub visible: bool,
    pub focused: bool,
}

pub struct SurfaceManager<const N: usize> {
    surfaces: [Option<Surface>; N],
    next_z: u64,
}

impl<const N: usize> SurfaceManager<N> {
    pub const fn new() -> Self {
        Self {
            surfaces: [None; N],
            next_z: 1,
        }
    }

    pub fn create(&mut self, owner: u64, id: u64) -> Result<(), RuntimeError> {
        if owner == 0 || id == 0 || self.surfaces.iter().flatten().any(|s| s.id == id) {
            return Err(RuntimeError::InvalidInput);
        }
        let next_z = self
            .next_z
            .checked_add(1)
            .ok_or(RuntimeError::CapacityExceeded)?;
        let slot = self
            .surfaces
            .iter_mut()
            .find(|entry| entry.is_none())
            .ok_or(RuntimeError::CapacityExceeded)?;
        *slot = Some(Surface {
            id,
            owner,
            z_order: self.next_z,
            visible: true,
            focused: false,
        });
        self.next_z = next_z;
        Ok(())
    }

    pub fn focus(&mut self, owner: u64, id: u64) -> Result<(), RuntimeError> {
        let target = self
            .surfaces
            .iter()
            .position(|entry| entry.is_some_and(|s| s.owner == owner && s.id == id))
            .ok_or(RuntimeError::InvalidInput)?;
        let next_z = self
            .next_z
            .checked_add(1)
            .ok_or(RuntimeError::CapacityExceeded)?;
        for surface in self.surfaces.iter_mut().flatten() {
            if surface.owner == owner {
                surface.focused = false;
            }
        }
        let surface = self.surfaces[target]
            .as_mut()
            .ok_or(RuntimeError::InvalidTransition)?;
        surface.focused = true;
        surface.visible = true;
        surface.z_order = self.next_z;
        self.next_z = next_z;
        Ok(())
    }

    pub fn close(&mut self, owner: u64, id: u64) -> Result<(), RuntimeError> {
        let slot = self
            .surfaces
            .iter_mut()
            .find(|entry| entry.is_some_and(|s| s.owner == owner && s.id == id))
            .ok_or(RuntimeError::InvalidInput)?;
        *slot = None;
        Ok(())
    }

    pub fn get_for_owner(&self, owner: u64, id: u64) -> Option<&Surface> {
        self.surfaces
            .iter()
            .flatten()
            .find(|surface| surface.owner == owner && surface.id == id)
    }
}

impl<const N: usize> Default for SurfaceManager<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum AccessibilitySource {
    Keyboard,
    Pointer,
    Touch,
    Switch,
    Voice,
    ScreenReader,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccessibilityEvent {
    pub owner: u64,
    pub sequence: u64,
    pub source: AccessibilitySource,
    pub payload_bytes: u16,
}

pub struct AccessibilityInputValidator<const N: usize> {
    owners: [Option<(u64, u64)>; N],
}

impl<const N: usize> AccessibilityInputValidator<N> {
    pub const fn new() -> Self {
        Self { owners: [None; N] }
    }

    pub fn validate(&mut self, event: AccessibilityEvent) -> Result<(), RuntimeError> {
        if event.owner == 0
            || event.sequence == 0
            || event.payload_bytes > MAX_ACCESSIBILITY_PAYLOAD
        {
            return Err(RuntimeError::InvalidInput);
        }
        if let Some(slot) = self
            .owners
            .iter_mut()
            .find(|entry| entry.is_some_and(|(owner, _)| owner == event.owner))
        {
            let (_, last_sequence) = slot.ok_or(RuntimeError::InvalidTransition)?;
            if event.sequence <= last_sequence {
                return Err(RuntimeError::IntegrityFailure);
            }
            *slot = Some((event.owner, event.sequence));
            return Ok(());
        }
        let slot = self
            .owners
            .iter_mut()
            .find(|entry| entry.is_none())
            .ok_or(RuntimeError::CapacityExceeded)?;
        *slot = Some((event.owner, event.sequence));
        Ok(())
    }
}

impl<const N: usize> Default for AccessibilityInputValidator<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum ThermalLevel {
    Cool,
    Warm,
    Hot,
    Critical,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WorkloadBudget {
    pub cpu_percent: u8,
    pub memory_mib: u32,
    pub background_slots: u8,
}

impl WorkloadBudget {
    pub fn derive(
        battery_percent: u8,
        thermal: ThermalLevel,
        on_external_power: bool,
    ) -> Result<Self, RuntimeError> {
        if battery_percent > 100 {
            return Err(RuntimeError::InvalidInput);
        }
        let mut budget = match thermal {
            ThermalLevel::Cool => Self {
                cpu_percent: 100,
                memory_mib: 2048,
                background_slots: 8,
            },
            ThermalLevel::Warm => Self {
                cpu_percent: 70,
                memory_mib: 1024,
                background_slots: 4,
            },
            ThermalLevel::Hot => Self {
                cpu_percent: 35,
                memory_mib: 512,
                background_slots: 1,
            },
            ThermalLevel::Critical => Self {
                cpu_percent: 10,
                memory_mib: 256,
                background_slots: 0,
            },
        };
        if !on_external_power && battery_percent <= 15 {
            budget.cpu_percent = budget.cpu_percent.min(40);
            budget.memory_mib = budget.memory_mib.min(512);
            budget.background_slots = budget.background_slots.min(1);
        }
        if !on_external_power && battery_percent <= 5 {
            budget.cpu_percent = budget.cpu_percent.min(20);
            budget.background_slots = 0;
        }
        Ok(budget)
    }
}

/// Validates an application-relative path before it reaches a VFS adapter.
pub fn validate_relative_path(path: &[u8]) -> Result<(), RuntimeError> {
    if path.is_empty()
        || path.len() > MAX_RELATIVE_PATH_BYTES
        || path[0] == b'/'
        || path.contains(&0)
        || path.contains(&b'\\')
        || path.contains(&b':')
        || core::str::from_utf8(path).is_err()
    {
        return Err(RuntimeError::InvalidInput);
    }
    let mut segment_start = 0usize;
    for (index, byte) in path.iter().enumerate() {
        if *byte < 0x20 {
            return Err(RuntimeError::InvalidInput);
        }
        if *byte == b'/' {
            let segment = &path[segment_start..index];
            if segment.is_empty() || segment == b"." || segment == b".." {
                return Err(RuntimeError::InvalidInput);
            }
            segment_start = index + 1;
        }
    }
    let last = &path[segment_start..];
    if last.is_empty() || last == b"." || last == b".." {
        return Err(RuntimeError::InvalidInput);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileOperation {
    Read,
    Write,
    Share,
}

pub trait FileGrantVerifier {
    fn verify(
        &self,
        owner: u64,
        path_sha256: [u8; 32],
        operation: FileOperation,
    ) -> Result<bool, RuntimeError>;
}

pub fn authorize_file_operation<V: FileGrantVerifier>(
    verifier: &V,
    owner: u64,
    path: &[u8],
    operation: FileOperation,
) -> Result<(), RuntimeError> {
    if owner == 0 {
        return Err(RuntimeError::InvalidInput);
    }
    validate_relative_path(path)?;
    if verifier.verify(owner, sha256(path), operation)? {
        Ok(())
    } else {
        Err(RuntimeError::IntegrityFailure)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DenyNotificationPolicy;
    impl NotificationPolicyVerifier for DenyNotificationPolicy {
        fn verify_quiet_mode(&self, _owner: u64, _enabled: bool) -> Result<bool, RuntimeError> {
            Ok(false)
        }
    }

    struct AllowNotificationPolicy;
    impl NotificationPolicyVerifier for AllowNotificationPolicy {
        fn verify_quiet_mode(&self, owner: u64, _enabled: bool) -> Result<bool, RuntimeError> {
            Ok(owner == 10)
        }
    }

    struct TestPrivacyAuthority {
        allowed: bool,
    }

    impl PrivacyAuthority for TestPrivacyAuthority {
        fn verify_grant(&self, grant: &PrivacyGrant, _now_ns: u64) -> Result<bool, RuntimeError> {
            Ok(self.allowed && grant.subject == 5)
        }

        fn verify_access(
            &self,
            subject: u64,
            _capability: SensitiveCapability,
            _purpose_sha256: [u8; 32],
            _now_ns: u64,
        ) -> Result<bool, RuntimeError> {
            Ok(self.allowed && subject == 5)
        }

        fn verify_revoke(
            &self,
            subject: u64,
            _capability: SensitiveCapability,
        ) -> Result<bool, RuntimeError> {
            Ok(self.allowed && subject == 5)
        }
    }

    #[test]
    fn notification_center_is_owner_scoped_and_quiet_mode_preserves_critical() {
        let mut center = NotificationCenter::<4>::new();
        center
            .publish(
                Notification::new(1, 10, NotificationPriority::Normal, 1, "Title", "Body").unwrap(),
            )
            .unwrap();
        assert!(center.get_for_owner(11, 0).is_none());
        assert!(center.get_for_owner(10, 0).is_some());
        assert_eq!(
            center.set_quiet_mode(10, true, &DenyNotificationPolicy),
            Err(RuntimeError::IntegrityFailure)
        );
        center
            .set_quiet_mode(10, true, &AllowNotificationPolicy)
            .unwrap();
        assert!(!center.interruption_allowed(10, NotificationPriority::High));
        assert!(center.interruption_allowed(10, NotificationPriority::Critical));
        assert!(center.dismiss(10, 1));
        assert!(!center.dismiss(11, 1));
    }

    #[test]
    fn notification_center_rejects_duplicate_ids_and_evicts_lowest_priority_first() {
        let mut center = NotificationCenter::<2>::new();
        center
            .publish(Notification::new(1, 7, NotificationPriority::Low, 1, "A", "").unwrap())
            .unwrap();
        center
            .publish(Notification::new(2, 7, NotificationPriority::High, 2, "B", "").unwrap())
            .unwrap();
        assert_eq!(
            center.publish(
                Notification::new(2, 8, NotificationPriority::Critical, 3, "C", "").unwrap()
            ),
            Err(RuntimeError::InvalidInput)
        );
        center
            .publish(Notification::new(3, 7, NotificationPriority::Normal, 4, "C", "").unwrap())
            .unwrap();
        assert_eq!(center.get_for_owner(7, 0).unwrap().id, 2);
        assert_eq!(center.get_for_owner(7, 1).unwrap().id, 3);
        assert_eq!(
            center.publish(
                Notification::new(4, 8, NotificationPriority::Normal, 5, "D", "").unwrap()
            ),
            Err(RuntimeError::CapacityExceeded)
        );
    }

    #[test]
    fn privacy_grants_are_purpose_bound_expiring_one_shot_and_revocable() {
        let mut privacy = PrivacyCenter::<4>::new();
        let purpose = "video-call";
        let digest = sha256(purpose.as_bytes());
        let grant =
            PrivacyGrant::for_purpose(5, SensitiveCapability::Camera, purpose, 100, true).unwrap();
        privacy
            .grant(grant, 10, &TestPrivacyAuthority { allowed: true })
            .unwrap();
        assert!(!privacy
            .authorize(
                5,
                SensitiveCapability::Camera,
                sha256(b"other"),
                20,
                &TestPrivacyAuthority { allowed: true }
            )
            .unwrap());
        assert!(privacy
            .authorize(
                5,
                SensitiveCapability::Camera,
                digest,
                20,
                &TestPrivacyAuthority { allowed: true }
            )
            .unwrap());
        assert!(!privacy
            .authorize(
                5,
                SensitiveCapability::Camera,
                digest,
                20,
                &TestPrivacyAuthority { allowed: true }
            )
            .unwrap());
        let persistent =
            PrivacyGrant::for_purpose(5, SensitiveCapability::Camera, purpose, 100, false).unwrap();
        privacy
            .grant(persistent, 20, &TestPrivacyAuthority { allowed: true })
            .unwrap();
        assert!(privacy
            .authorize(
                5,
                SensitiveCapability::Camera,
                digest,
                30,
                &TestPrivacyAuthority { allowed: true }
            )
            .unwrap());
        assert!(privacy
            .revoke(
                5,
                SensitiveCapability::Camera,
                &TestPrivacyAuthority { allowed: true }
            )
            .unwrap());
        assert_eq!(privacy.active_grant_count(), 0);
    }

    #[test]
    fn privacy_grants_reject_unauthorized_and_overlong_expiration() {
        let mut privacy = PrivacyCenter::<1>::new();
        let grant =
            PrivacyGrant::for_purpose(5, SensitiveCapability::Location, "navigation", 100, false)
                .unwrap();
        assert_eq!(
            privacy.grant(grant, 10, &TestPrivacyAuthority { allowed: false }),
            Err(RuntimeError::IntegrityFailure)
        );
        let too_long = PrivacyGrant::for_purpose(
            5,
            SensitiveCapability::Location,
            "navigation",
            MAX_PRIVACY_GRANT_LIFETIME_NS + 11,
            false,
        )
        .unwrap();
        assert_eq!(
            privacy.grant(too_long, 10, &TestPrivacyAuthority { allowed: true }),
            Err(RuntimeError::InvalidInput)
        );
    }

    #[test]
    fn privacy_grants_expire_at_the_boundary() {
        let mut privacy = PrivacyCenter::<1>::new();
        let grant =
            PrivacyGrant::for_purpose(5, SensitiveCapability::Microphone, "dictation", 50, false)
                .unwrap();
        privacy
            .grant(grant, 10, &TestPrivacyAuthority { allowed: true })
            .unwrap();
        assert!(!privacy
            .authorize(
                5,
                SensitiveCapability::Microphone,
                sha256(b"dictation"),
                50,
                &TestPrivacyAuthority { allowed: true }
            )
            .unwrap());
        assert_eq!(privacy.active_grant_count(), 0);
    }

    #[test]
    fn surface_manager_enforces_owner_scoped_focus_and_close() {
        let mut surfaces = SurfaceManager::<3>::new();
        surfaces.create(10, 1).unwrap();
        surfaces.create(10, 2).unwrap();
        surfaces.create(11, 3).unwrap();
        assert_eq!(surfaces.focus(11, 1), Err(RuntimeError::InvalidInput));
        surfaces.focus(10, 1).unwrap();
        surfaces.focus(10, 2).unwrap();
        assert!(!surfaces.get_for_owner(10, 1).unwrap().focused);
        assert!(surfaces.get_for_owner(10, 2).unwrap().focused);
        assert_eq!(surfaces.close(11, 2), Err(RuntimeError::InvalidInput));
        surfaces.close(10, 2).unwrap();
        assert!(surfaces.get_for_owner(10, 2).is_none());
    }

    #[test]
    fn accessibility_input_is_bounded_and_replay_protected_per_owner() {
        let mut validator = AccessibilityInputValidator::<2>::new();
        let event = AccessibilityEvent {
            owner: 1,
            sequence: 1,
            source: AccessibilitySource::Switch,
            payload_bytes: 64,
        };
        assert_eq!(validator.validate(event), Ok(()));
        assert_eq!(
            validator.validate(event),
            Err(RuntimeError::IntegrityFailure)
        );
        assert_eq!(
            validator.validate(AccessibilityEvent {
                sequence: 2,
                payload_bytes: MAX_ACCESSIBILITY_PAYLOAD + 1,
                ..event
            }),
            Err(RuntimeError::InvalidInput)
        );
        assert_eq!(
            validator.validate(AccessibilityEvent {
                owner: 0,
                sequence: 2,
                ..event
            }),
            Err(RuntimeError::InvalidInput)
        );
        assert_eq!(
            validator.validate(AccessibilityEvent {
                owner: 2,
                sequence: 1,
                ..event
            }),
            Ok(())
        );
        assert_eq!(
            validator.validate(AccessibilityEvent {
                owner: 3,
                sequence: 1,
                ..event
            }),
            Err(RuntimeError::CapacityExceeded)
        );
    }

    #[test]
    fn resource_budget_degrades_for_thermal_and_low_battery() {
        let normal = WorkloadBudget::derive(90, ThermalLevel::Cool, false).unwrap();
        let critical = WorkloadBudget::derive(3, ThermalLevel::Critical, false).unwrap();
        assert_eq!(normal.cpu_percent, 100);
        assert_eq!(critical.cpu_percent, 10);
        assert_eq!(critical.background_slots, 0);
        let low_battery = WorkloadBudget::derive(10, ThermalLevel::Cool, false).unwrap();
        assert_eq!(low_battery.cpu_percent, 40);
        assert_eq!(low_battery.memory_mib, 512);
        assert_eq!(
            WorkloadBudget::derive(101, ThermalLevel::Cool, false),
            Err(RuntimeError::InvalidInput)
        );
    }

    struct AllowFileGrant;
    impl FileGrantVerifier for AllowFileGrant {
        fn verify(
            &self,
            owner: u64,
            path_sha256: [u8; 32],
            _operation: FileOperation,
        ) -> Result<bool, RuntimeError> {
            Ok(owner == 7 && path_sha256 == sha256(b"Documents/report.txt"))
        }
    }

    #[test]
    fn scoped_file_access_rejects_traversal_and_requires_exact_grant() {
        assert_eq!(validate_relative_path(b"Documents/report.txt"), Ok(()));
        for invalid in [
            b"../secret".as_slice(),
            b"/etc/passwd",
            b"a//b",
            b"a/./b",
            b"a/../b",
            b"C:/secret",
            b"a\\b",
        ] {
            assert_eq!(
                validate_relative_path(invalid),
                Err(RuntimeError::InvalidInput)
            );
        }
        assert_eq!(
            authorize_file_operation(
                &AllowFileGrant,
                7,
                b"Documents/report.txt",
                FileOperation::Read
            ),
            Ok(())
        );
        assert_eq!(
            authorize_file_operation(
                &AllowFileGrant,
                8,
                b"Documents/report.txt",
                FileOperation::Read
            ),
            Err(RuntimeError::IntegrityFailure)
        );
    }
}
