# Milestone 4.9 — Orbi OS Core Services

## Delivered host-reference services
- Priority-aware owner-scoped notifications with bounded retention and authorized quiet-mode policy that preserves critical interruption eligibility.
- Purpose-bound privacy grants with expiration, one-shot use and revocation.
- Bounded surface/window manager with owner-scoped focus.
- Signed-manifest admission contract and explicit application lifecycle/quarantine.
- Bounded accessibility input event validation.
- Thermal/battery-aware CPU, memory and background budgets.
- Owner-scoped file operations with traversal protection and authorization.
- Bounded no_std Rust service lifecycle registry with owner identity, owner-scoped lookup/transitions, monotonic generations, fail-closed transition validation, required-service readiness gating and optional-service degradation.

## Validation
Ten new core-service tests plus existing system-service tests cover ownership, capacity, expiration, revocation, invalid transitions, quarantine, path traversal, authorization and resource degradation. Native Rust service lifecycle tests cover duplicate registration, capacity, required/optional readiness, stale generations and failure reporting; Rust workspace tests and Clippy pass in GitHub Actions.

## Remaining
The service catalog and lifecycle registry are contracts, not complete device daemons. Native notification/privacy daemons, compositor, VFS, package manager, hardware input stack, accessibility speech/caption implementations, persistent grants and device validation remain outstanding.

## Branch continuation
- Privacy grant use now requires the exact purpose string originally granted; mismatched purposes fail closed without consuming a valid grant.
- Device discovery admission/quarantine is exposed as a sensitive system-service operation requiring explicit operation grants.
- Privacy grants reject malformed clock values and non-boolean one-shot flags; invalid authorization clock values fail closed, and invalid audit times are rejected.
- Notification quiet mode is owner-scoped, authorization-gated, and does not suppress critical-priority interruption eligibility. Notification retention and quiet-mode owner state also have independent global capacity bounds.
- Service registry exposes owner-scoped lookup and lifecycle transition methods; an empty registry cannot report boot readiness.
- Physical page allocation now records allocated ranges and rejects release of pages that were never allocated, are reserved, or lie outside usable memory. Multi-page allocations can be safely returned page-by-page.

## Privacy/security continuation
- The privacy reference now exposes a bounded hash-chained access ledger for grant, allow/deny, expiry and revoke events. Purpose text is represented by a digest in each event; the ledger supports owner-scoped queries, retention checkpoints and tamper detection within the retained window.
- Privacy dashboard and permission manager availability is gated on the device's secure-storage capability. A declared feature string cannot override a negative secure-storage or background-execution capability flag, and unavailable services cannot be authorized.
- The durable Rust capability authority remains the protected Trust-domain path for object-scoped grants, attenuation, budgets and revocation epochs. The Python privacy ledger is a host reference, not the persistent device permission store.

- Multiple independent purpose-scoped grants for the same application/capability can coexist. Authorization selects the exact purpose, while revocation removes all grants for that subject/capability and is audited as one operation.


## Native Rust service contracts added in this batch
- Fixed-capacity notification centre with owner-scoped retrieval in priority-descending, oldest-first order, bounded retention, priority-aware eviction and critical-interruption behavior in quiet mode.
- Quiet-mode changes require an injected NotificationPolicyVerifier; callers cannot authorize themselves with a boolean flag.
- PrivacyCenter supports purpose-digest-bound grants, trusted monotonic expiry, one-shot use and revocation. Grant, access and revoke paths require a PrivacyAuthority adapter that receives the exact subject, capability and purpose context.
- Bounded surface manager enforces owner-scoped focus and close operations.
- Accessibility input validator enforces per-owner monotonic sequence numbers and bounded payload sizes.
- WorkloadBudget derives CPU, memory and background limits from thermal level, battery state and external power.
- Relative file path validation rejects absolute paths, traversal segments, empty segments, Windows separators, drive/ADS syntax, NUL/control bytes and invalid UTF-8. File operations require a FileGrantVerifier over the owner, path digest and exact operation.
- Rust regression tests cover priority ordering/eviction, owner isolation, quiet-mode authorization, privacy expiry/one-shot/revocation, surface focus, accessibility replay, resource degradation and scoped file authorization.

These are trusted-core contracts, not persistent daemons. Production still needs authenticated Trust Authority IPC adapters, durable encrypted permission/audit storage, no-follow VFS operations, actual compositor/input/accessibility and notification services, and hardware validation.
