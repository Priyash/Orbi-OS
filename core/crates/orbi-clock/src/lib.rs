//! Trusted clock primitives for Orbi's clock/event fabric.
//!
//! Calendar time schedules user-visible events. Monotonic time governs leases,
//! timeouts and execution budgets. They must never be interchangeable. A
//! persisted lease is meaningful only in the boot epoch that created it; when
//! the boot epoch changes, the task requires reconciliation.
//!
//! Hardware access is supplied through narrow source traits. This crate does
//! not perform MMIO or install interrupt handlers; those belong to the selected
//! board BSP and trusted clock-service protection domain.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BootEpochId([u8; 16]);

impl BootEpochId {
    /// The trusted boot service must generate this ID from the OS CSPRNG once
    /// per boot and persist it for the lifetime of that boot.
    pub fn from_bytes(bytes: [u8; 16]) -> Result<Self, ClockError> {
        if bytes.iter().all(|byte| *byte == 0) {
            return Err(ClockError::InvalidBootEpoch);
        }
        Ok(Self(bytes))
    }

    pub fn to_hex(self) -> String {
        self.0
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<Vec<_>>()
            .join("")
    }

    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonotonicInstant {
    boot_epoch: BootEpochId,
    ticks_ns: u64,
}

impl MonotonicInstant {
    /// Only the trusted clock-service adapter should construct values returned
    /// to scheduler and task-store code.
    pub fn from_clock_service(boot_epoch: BootEpochId, ticks_ns: u64) -> Self {
        Self {
            boot_epoch,
            ticks_ns,
        }
    }

    pub fn boot_epoch(self) -> BootEpochId {
        self.boot_epoch
    }
    pub fn ticks_ns(self) -> u64 {
        self.ticks_ns
    }

    pub fn deadline_after(self, duration_ns: u64) -> Result<MonotonicDeadline, ClockError> {
        let deadline_ns = self
            .ticks_ns
            .checked_add(duration_ns)
            .ok_or(ClockError::Overflow)?;
        Ok(MonotonicDeadline {
            boot_epoch: self.boot_epoch,
            deadline_ns,
        })
    }

    pub fn elapsed_since(self, earlier: Self) -> Result<u64, ClockError> {
        if self.boot_epoch != earlier.boot_epoch {
            return Err(ClockError::DifferentBootEpoch);
        }
        self.ticks_ns
            .checked_sub(earlier.ticks_ns)
            .ok_or(ClockError::MonotonicRegression)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonotonicDeadline {
    boot_epoch: BootEpochId,
    deadline_ns: u64,
}

impl MonotonicDeadline {
    pub fn boot_epoch(self) -> BootEpochId {
        self.boot_epoch
    }
    pub fn deadline_ns(self) -> u64 {
        self.deadline_ns
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaseAssessment {
    Active,
    Expired,
    ReconcileAfterReboot,
}

/// Assess a durable worker lease without consulting calendar time.
pub fn assess_lease(deadline: MonotonicDeadline, now: MonotonicInstant) -> LeaseAssessment {
    if deadline.boot_epoch != now.boot_epoch {
        LeaseAssessment::ReconcileAfterReboot
    } else if now.ticks_ns >= deadline.deadline_ns {
        LeaseAssessment::Expired
    } else {
        LeaseAssessment::Active
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarTrust {
    Verified,
    Unverified,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarInstant {
    unix_seconds: u64,
    trust: CalendarTrust,
}

impl CalendarInstant {
    /// The hardware RTC/time-sync adapter supplies the trust classification.
    pub fn from_clock_service(unix_seconds: u64, trust: CalendarTrust) -> Self {
        Self {
            unix_seconds,
            trust,
        }
    }

    pub fn unix_seconds(self) -> u64 {
        self.unix_seconds
    }
    pub fn trust(self) -> CalendarTrust {
        self.trust
    }

    pub fn is_due(self, due_at_unix: u64) -> Result<bool, ClockError> {
        if self.trust != CalendarTrust::Verified {
            return Err(ClockError::UntrustedCalendarTime);
        }
        Ok(self.unix_seconds >= due_at_unix)
    }
}

/// Errors returned by board-provided monotonic counter adapters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CounterSourceError {
    Unavailable,
}

/// Read-only stable counter contract. The selected source must have a stable,
/// documented frequency and continue across the suspend states Orbi supports.
pub trait MonotonicCounterSource {
    fn read_ticks(&mut self) -> Result<u64, CounterSourceError>;
    fn frequency_hz(&self) -> u64;
}

/// Supplies cryptographically strong bytes from the platform entropy service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntropySourceError {
    Unavailable,
}

pub trait BootEntropySource {
    fn fill_secure_random(&mut self, output: &mut [u8]) -> Result<(), EntropySourceError>;
}

/// Trusted in-process clock authority. A production implementation belongs in
/// `clock_service` and receives sources from the BSP/entropy protection domain.
pub struct BootClock<C> {
    counter: C,
    boot_epoch: BootEpochId,
    frequency_hz: u64,
    last_ticks: Option<u64>,
    last_ns: Option<u64>,
}

impl<C: MonotonicCounterSource> BootClock<C> {
    pub fn initialise<E: BootEntropySource>(
        counter: C,
        entropy: &mut E,
    ) -> Result<Self, ClockError> {
        let frequency_hz = counter.frequency_hz();
        if frequency_hz == 0 {
            return Err(ClockError::InvalidCounterFrequency);
        }
        let mut bytes = [0_u8; 16];
        entropy
            .fill_secure_random(&mut bytes)
            .map_err(|_| ClockError::EntropyUnavailable)?;
        let boot_epoch = BootEpochId::from_bytes(bytes)?;
        Ok(Self {
            counter,
            boot_epoch,
            frequency_hz,
            last_ticks: None,
            last_ns: None,
        })
    }

    /// Convert counter ticks using integer arithmetic and reject any regression.
    pub fn now(&mut self) -> Result<MonotonicInstant, ClockError> {
        let ticks = self
            .counter
            .read_ticks()
            .map_err(|_| ClockError::CounterUnavailable)?;
        if self.last_ticks.is_some_and(|last| ticks < last) {
            return Err(ClockError::MonotonicRegression);
        }
        let nanos = (u128::from(ticks) * 1_000_000_000_u128) / u128::from(self.frequency_hz);
        let nanos = u64::try_from(nanos).map_err(|_| ClockError::Overflow)?;
        if self.last_ns.is_some_and(|last| nanos < last) {
            return Err(ClockError::MonotonicRegression);
        }
        self.last_ticks = Some(ticks);
        self.last_ns = Some(nanos);
        Ok(MonotonicInstant::from_clock_service(self.boot_epoch, nanos))
    }

    pub fn boot_epoch(&self) -> BootEpochId {
        self.boot_epoch
    }
    pub fn into_source(self) -> C {
        self.counter
    }
}

/// Bounded deadline queue for timer/event delivery. It emits task identifiers;
/// it never executes the task or grants authority to an agent.
pub struct DeadlineQueue {
    boot_epoch: BootEpochId,
    capacity: usize,
    by_deadline: BTreeMap<(u64, String), ()>,
    by_task: HashMap<String, u64>,
    last_observed_ns: Option<u64>,
}

impl DeadlineQueue {
    pub fn new(boot_epoch: BootEpochId, capacity: usize) -> Result<Self, ClockError> {
        if capacity == 0 {
            return Err(ClockError::InvalidQueueCapacity);
        }
        Ok(Self {
            boot_epoch,
            capacity,
            by_deadline: BTreeMap::new(),
            by_task: HashMap::new(),
            last_observed_ns: None,
        })
    }

    pub fn len(&self) -> usize {
        self.by_task.len()
    }
    pub fn is_empty(&self) -> bool {
        self.by_task.is_empty()
    }

    pub fn schedule(
        &mut self,
        task_id: &str,
        deadline: MonotonicDeadline,
    ) -> Result<(), ClockError> {
        if task_id.is_empty()
            || task_id.len() > 128
            || !task_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_-.:".contains(c))
        {
            return Err(ClockError::InvalidTaskId);
        }
        if deadline.boot_epoch != self.boot_epoch {
            return Err(ClockError::DifferentBootEpoch);
        }
        if self.by_task.contains_key(task_id) {
            return Err(ClockError::DuplicateDeadline);
        }
        if self.by_task.len() >= self.capacity {
            return Err(ClockError::QueueFull);
        }
        self.by_deadline
            .insert((deadline.deadline_ns, task_id.to_owned()), ());
        self.by_task
            .insert(task_id.to_owned(), deadline.deadline_ns);
        Ok(())
    }

    pub fn cancel(&mut self, task_id: &str) -> bool {
        let Some(deadline) = self.by_task.remove(task_id) else {
            return false;
        };
        self.by_deadline.remove(&(deadline, task_id.to_owned()));
        true
    }

    /// Return due tasks in deadline order, bounded by `max_events`.
    pub fn pop_due(
        &mut self,
        now: MonotonicInstant,
        max_events: usize,
    ) -> Result<Vec<String>, ClockError> {
        if now.boot_epoch != self.boot_epoch {
            return Err(ClockError::DifferentBootEpoch);
        }
        if self
            .last_observed_ns
            .is_some_and(|last| now.ticks_ns < last)
        {
            return Err(ClockError::MonotonicRegression);
        }
        self.last_observed_ns = Some(now.ticks_ns);
        if max_events == 0 {
            return Ok(Vec::new());
        }
        let mut due = Vec::new();
        while due.len() < max_events {
            let Some(((deadline_ns, task_id), _)) = self.by_deadline.first_key_value() else {
                break;
            };
            let due_key = (*deadline_ns, task_id.clone());
            if due_key.0 > now.ticks_ns {
                break;
            }
            self.by_deadline.remove(&due_key);
            self.by_task.remove(&due_key.1);
            due.push(due_key.1);
        }
        Ok(due)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockError {
    InvalidBootEpoch,
    DifferentBootEpoch,
    MonotonicRegression,
    UntrustedCalendarTime,
    Overflow,
    EntropyUnavailable,
    CounterUnavailable,
    InvalidCounterFrequency,
    InvalidQueueCapacity,
    InvalidTaskId,
    DuplicateDeadline,
    QueueFull,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    fn boot(value: u8) -> BootEpochId {
        BootEpochId::from_bytes([value; 16]).unwrap()
    }

    struct FakeCounter {
        reads: VecDeque<u64>,
        frequency: u64,
    }
    impl MonotonicCounterSource for FakeCounter {
        fn read_ticks(&mut self) -> Result<u64, CounterSourceError> {
            self.reads
                .pop_front()
                .ok_or(CounterSourceError::Unavailable)
        }
        fn frequency_hz(&self) -> u64 {
            self.frequency
        }
    }

    struct FakeEntropy {
        bytes: [u8; 16],
        fail: bool,
    }
    impl BootEntropySource for FakeEntropy {
        fn fill_secure_random(&mut self, output: &mut [u8]) -> Result<(), EntropySourceError> {
            if self.fail {
                return Err(EntropySourceError::Unavailable);
            }
            output.copy_from_slice(&self.bytes);
            Ok(())
        }
    }

    #[test]
    fn lease_uses_monotonic_ticks_within_one_boot() {
        let start = MonotonicInstant::from_clock_service(boot(1), 1_000);
        let deadline = start.deadline_after(500).unwrap();
        assert_eq!(
            assess_lease(
                deadline,
                MonotonicInstant::from_clock_service(boot(1), 1_499)
            ),
            LeaseAssessment::Active
        );
        assert_eq!(
            assess_lease(
                deadline,
                MonotonicInstant::from_clock_service(boot(1), 1_500)
            ),
            LeaseAssessment::Expired
        );
    }

    #[test]
    fn rebooted_lease_requires_reconciliation_even_if_new_clock_is_small() {
        let deadline = MonotonicInstant::from_clock_service(boot(1), 10_000)
            .deadline_after(5_000)
            .unwrap();
        let after_reboot = MonotonicInstant::from_clock_service(boot(2), 1);
        assert_eq!(
            assess_lease(deadline, after_reboot),
            LeaseAssessment::ReconcileAfterReboot
        );
    }

    #[test]
    fn monotonic_regression_and_cross_boot_subtraction_are_rejected() {
        let first = MonotonicInstant::from_clock_service(boot(1), 200);
        let earlier = MonotonicInstant::from_clock_service(boot(1), 201);
        assert_eq!(
            first.elapsed_since(earlier),
            Err(ClockError::MonotonicRegression)
        );
        assert_eq!(
            first.elapsed_since(MonotonicInstant::from_clock_service(boot(2), 1)),
            Err(ClockError::DifferentBootEpoch)
        );
    }

    #[test]
    fn calendar_schedules_require_verified_wall_clock() {
        let verified = CalendarInstant::from_clock_service(1_000, CalendarTrust::Verified);
        assert_eq!(verified.is_due(999), Ok(true));
        assert_eq!(verified.is_due(1_001), Ok(false));
        let unverified = CalendarInstant::from_clock_service(1_000, CalendarTrust::Unverified);
        assert_eq!(
            unverified.is_due(999),
            Err(ClockError::UntrustedCalendarTime)
        );
    }

    #[test]
    fn zero_boot_epoch_is_rejected() {
        assert_eq!(
            BootEpochId::from_bytes([0; 16]),
            Err(ClockError::InvalidBootEpoch)
        );
    }

    #[test]
    fn boot_clock_uses_entropy_epoch_and_converts_counter_to_nanoseconds() {
        let source = FakeCounter {
            reads: VecDeque::from(vec![2_400, 4_800]),
            frequency: 2_400,
        };
        let mut entropy = FakeEntropy {
            bytes: [9; 16],
            fail: false,
        };
        let mut clock = BootClock::initialise(source, &mut entropy).unwrap();
        assert_eq!(clock.now().unwrap().ticks_ns(), 1_000_000_000);
        assert_eq!(clock.now().unwrap().ticks_ns(), 2_000_000_000);
        assert_eq!(clock.boot_epoch(), boot(9));
    }

    #[test]
    fn boot_clock_rejects_counter_regression_and_unavailable_source() {
        let source = FakeCounter {
            reads: [100, 99].into(),
            frequency: 100,
        };
        let mut entropy = FakeEntropy {
            bytes: [7; 16],
            fail: false,
        };
        let mut clock = BootClock::initialise(source, &mut entropy).unwrap();
        assert!(clock.now().is_ok());
        assert_eq!(clock.now(), Err(ClockError::MonotonicRegression));

        let source = FakeCounter {
            reads: VecDeque::new(),
            frequency: 100,
        };
        let mut entropy = FakeEntropy {
            bytes: [8; 16],
            fail: false,
        };
        let mut clock = BootClock::initialise(source, &mut entropy).unwrap();
        assert_eq!(clock.now(), Err(ClockError::CounterUnavailable));
    }

    #[test]
    fn boot_clock_rejects_invalid_frequency_entropy_and_overflow() {
        let mut entropy = FakeEntropy {
            bytes: [1; 16],
            fail: false,
        };
        let zero_frequency = FakeCounter {
            reads: VecDeque::from(vec![1]),
            frequency: 0,
        };
        assert!(matches!(
            BootClock::initialise(zero_frequency, &mut entropy),
            Err(ClockError::InvalidCounterFrequency)
        ));

        let source = FakeCounter {
            reads: VecDeque::from(vec![1]),
            frequency: 1,
        };
        let mut unavailable_entropy = FakeEntropy {
            bytes: [1; 16],
            fail: true,
        };
        assert!(matches!(
            BootClock::initialise(source, &mut unavailable_entropy),
            Err(ClockError::EntropyUnavailable)
        ));

        let source = FakeCounter {
            reads: VecDeque::from(vec![1]),
            frequency: 1,
        };
        let mut zero_epoch_entropy = FakeEntropy {
            bytes: [0; 16],
            fail: false,
        };
        assert!(matches!(
            BootClock::initialise(source, &mut zero_epoch_entropy),
            Err(ClockError::InvalidBootEpoch)
        ));

        let source = FakeCounter {
            reads: VecDeque::from(vec![u64::MAX]),
            frequency: 1,
        };
        let mut entropy = FakeEntropy {
            bytes: [3; 16],
            fail: false,
        };
        let mut clock = BootClock::initialise(source, &mut entropy).unwrap();
        assert_eq!(clock.now(), Err(ClockError::Overflow));
    }

    #[test]
    fn deadline_queue_is_bounded_sorted_cancellable_and_boot_scoped() {
        let epoch = boot(4);
        let now = MonotonicInstant::from_clock_service(epoch, 100);
        let mut queue = DeadlineQueue::new(epoch, 2).unwrap();
        queue
            .schedule("later", now.deadline_after(30).unwrap())
            .unwrap();
        queue
            .schedule("earlier", now.deadline_after(10).unwrap())
            .unwrap();
        assert_eq!(
            queue.schedule("overflow", now.deadline_after(40).unwrap()),
            Err(ClockError::QueueFull)
        );
        assert_eq!(
            queue
                .pop_due(MonotonicInstant::from_clock_service(epoch, 115), 8)
                .unwrap(),
            vec!["earlier"]
        );
        assert!(queue.cancel("later"));
        assert!(queue.is_empty());
        assert_eq!(
            queue.pop_due(MonotonicInstant::from_clock_service(boot(5), 200), 1),
            Err(ClockError::DifferentBootEpoch)
        );
    }

    #[test]
    fn deadline_queue_rejects_monotonic_regression() {
        let epoch = boot(6);
        let mut queue = DeadlineQueue::new(epoch, 4).unwrap();
        assert_eq!(
            queue.pop_due(MonotonicInstant::from_clock_service(epoch, 20), 1),
            Ok(Vec::new())
        );
        assert_eq!(
            queue.pop_due(MonotonicInstant::from_clock_service(epoch, 19), 1),
            Err(ClockError::MonotonicRegression)
        );
    }

    #[test]
    fn deadline_queue_rejects_duplicate_or_malformed_task_ids() {
        let epoch = boot(1);
        let now = MonotonicInstant::from_clock_service(epoch, 0);
        let mut queue = DeadlineQueue::new(epoch, 4).unwrap();
        let deadline = now.deadline_after(1).unwrap();
        queue.schedule("task:1", deadline).unwrap();
        assert_eq!(
            queue.schedule("task:1", deadline),
            Err(ClockError::DuplicateDeadline)
        );
        assert_eq!(
            queue.schedule("bad task", deadline),
            Err(ClockError::InvalidTaskId)
        );
        assert_eq!(
            queue.schedule(
                "old-boot",
                MonotonicInstant::from_clock_service(boot(2), 0)
                    .deadline_after(1)
                    .unwrap()
            ),
            Err(ClockError::DifferentBootEpoch)
        );
    }
}
