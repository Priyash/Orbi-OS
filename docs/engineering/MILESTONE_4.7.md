# Milestone 4.7 — Native OS Capability Foundation

**Status:** Native device-aware service registry and capability-gated authorization contract implemented; production daemons and Trust Authority adapter integration remain subsequent platform work.

Orbi must provide the expected functionality of a complete operating system, while retaining its intent-native experience and Fabric architecture. Feature inspiration from iOS, Android and ColorOS is translated into original, platform-neutral service contracts; no proprietary implementation, branding or visual assets are copied.

## Native system capability families
- Notifications, quiet modes and notification priority.
- Quick controls and adaptive system surfaces.
- Privacy dashboard, sensor-use indicators and permission history.
- Fine-grained permission manager with explicit grants and revocation.
- Accessibility: screen reader, captions, magnification, switch access and reduced motion.
- Multitasking, concurrent Spaces and picture-in-picture surfaces.
- Files, sharing, provenance and scoped access.
- Encrypted backup, selective restore and export.
- Cross-device continuity and shared input through Orbi Fabric.
- Battery, thermal and background-power management.
- Signed updates, recovery and rollback.
- Contained application compatibility runtime.
- Input, peripherals, network, identity, widgets and voice.
- User-authored automation with budgets and approvals.

## Delivered
- Native `orbi-platform-runtime` now contains a fixed-capacity, no-allocation OS service registry with explicit device-surface and hardware-feature negotiation.
- Sensitive operations require an injected ServiceGrantVerifier adapter; the registry never accepts a caller-constructed grant bitset.
- Native ServiceRegistry provides bounded owner-scoped lifecycle transitions, monotonic generations and required-service readiness gates.
- Rust tests cover headless degradation, secure-storage/verified-boot feature dependencies, trusted grant-verifier decisions and unavailable-service denial.
- `services/core/system_services.py` defines device profiles, service catalog, hardware/surface feature negotiation and explicit authorization checks for sensitive operations.
- Headless and constrained nodes degrade gracefully; role names do not imply hardware security features.
- Regression tests cover full-device availability, headless degradation, permission enforcement, malformed device profiles, invalid authorization inputs, unknown-service fail-closed behavior and verified-boot feature requirements.

## Not yet production implementations
This milestone is a service catalog/reference contract, not finished notification daemon, window manager, package manager, filesystem, driver stack, telephony stack, app runtime, accessibility engine, update client or shell. Those require subsequent implementation milestones and target hardware.

## Branch continuation
- Added signed, allowlisted device discovery contracts to Hardware Fabric, including hotplug sequence replay rejection and explicit removal/quarantine lifecycle.
- Exposed device discovery through a capability-gated system service. This remains a host-reference contract pending real bus enumeration, driver sandboxing and hardware trust integration.
- Added owner-scoped notification quiet-mode policy: normal interruptions are suppressed while critical notifications remain eligible; changing the mode requires explicit authorization.
- Hardened privacy grant clock inputs, one-shot type validation and thermal-threshold configuration against NaN, infinity and boolean-as-number edge cases.

- Added a bounded, hash-chained privacy access ledger for permission grants, successful/denied access, expiration and revocation. Audit entries retain a digest of the stated purpose rather than raw purpose text; owner-scoped reads, bounded retention checkpoints and integrity verification are covered by regression tests.
- Sensitive privacy services now require platform-declared secure storage, and service authorization also checks that the service is actually available on the device. A contradictory feature string cannot override the device profile's secure-storage or background-execution capability flags.
- The audit ledger remains an in-memory host reference. Durable encrypted permission storage, hardware-backed audit anchoring and production sensor mediation are still platform integration gates.
