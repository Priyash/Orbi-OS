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
