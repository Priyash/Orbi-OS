# Milestone 4.7 — Native OS Capability Foundation

**Status:** OS-level service catalog and capability-gated availability reference implemented.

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
