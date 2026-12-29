# Milestone 4.2 — Production AgentOS Integration and Hardware Fabric

**Status:** Host-reference integration authored; platform production gates remain.

## Scope

Connect the AgentOS runtime to a service boundary and establish a reusable
hardware portability architecture spanning more than mobile devices.

## Delivered in this increment

- `platform/agent-runtime/orbi_agent_service.py`: bounded service facade for
  intent admission, execution, approval, cancellation, scheduling and status.
- Authenticated principal binding: owner identity comes from a principal context
  verified by an injected `PrincipalVerifier`, never from request JSON;
  per-operation permissions are required. The production verifier must be
  backed by the Trust Authority and authenticated platform IPC.
- Request size limits, strict JSON normalization and unknown-field rejection.
- Plan ownership checks for read, run, approve, schedule and cancel operations.
- Cancellation delegates to the worker executor and preserves uncertain-work
  quarantine semantics.
- `platform/hardware-fabric/hardware_fabric.py`: hardware profile validation,
  support tiers, driver admission, architecture/ABI matching, subsystem checks,
  privilege boundaries and trusted-node placement policy.
- Hardware portability strategy for x86_64, AArch64 and RISC-V; Linux/AOSP
  practical deployment, seL4 research, BSPs, firmware and device classes.
- Tests for AgentOS service boundary and hardware fabric policy.

## Validation evidence

See `docs/VALIDATION_REPORT_4.2.md`. Host tests validate the reference API and
policy logic only. They do not prove authenticated kernel IPC, production
cryptographic signatures, actual driver loading, board boot, or hardware
compatibility.

## Acceptance status

- [x] AgentOS user-service facade for intent/run/status/approve/cancel/schedule.
- [x] Principal-derived owner identity and operation-level permission checks.
- [x] Unknown request fields and oversized requests rejected.
- [x] Owner isolation enforced across plan operations.
- [x] Hardware profiles and support tiers defined.
- [x] Driver package admission checks architecture, ABI, subsystem, digest,
      publisher identity, signature-verifier result and privilege policy.
- [x] Node placement checks online/enrolled state, resources, accelerators and
      local-data restrictions; no authority transfer is implied.
- [x] Multi-device portability architecture documented beyond mobile.
- [ ] Production authenticated Rust IPC adapter and service daemon.
- [ ] Concrete planner/inference-router adapter with local/cloud consent tests.
- [ ] Trust Authority-backed approval verifier and live capability adapter.
- [ ] Encrypted journal and real Space Store artifact backend.
- [ ] Native worker executor bound to Rust supervisor leases and epochs.
- [ ] Successful clone3+cgroup+bubblewrap execution on provisioned Linux host.
- [ ] x86_64 reference image, then AArch64 board bring-up and RISC-V CI.
- [ ] Signed driver update/rollback, secure boot and hardware keystore tests.

## Release decision

Milestone 4.2 is **host-reference complete for the delivered service facade
and hardware policy layer**, not production-complete. Production IPC, cryptographic
providers, sandboxed workers, encrypted persistence and physical device ports
remain explicit acceptance gates. No PR or PR branch is part of this milestone.
