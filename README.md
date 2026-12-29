# Orbi OS

Orbi OS is an intent-native operating environment built around voice and visual interaction, accountable agents, user-owned Spaces, adaptive local/cloud inference, explicit privacy controls and continuity across supported consumer electronics.

**Orbi OS and Orbi Fabric are co-equal product pillars.** Orbi OS provides the operating environment; Orbi Fabric enrolls eligible devices and distributes approved workloads and Space continuity without transferring blanket authority.

## Repository map

| Domain | Ownership |
|---|---|
| `core/` | Trusted, platform-independent OS foundation: intent, policy, capabilities, scheduler, context, execution and lifecycle. |
| `fabric/` | Orbi Fabric: node identity/enrollment, discovery, transport, placement, checkpointing and Space mobility. |
| `platforms/` | Hardware/OS backends: x86_64 UEFI, Linux, seL4, shared boot/runtime contracts and future architectures. |
| `services/` | Privileged OS services: AgentOS reference, privacy/system services and updates. |
| `apps/` | User-facing experiences: Intent Horizon prototype and shell reference. |
| `runtimes/` | Agent, inference, worker and compatibility engines as implementations land. |
| `sdk/` | Public APIs, developer SDK and extension contracts. |
| `tools/` | Build generators, simulators, diagnostics and developer utilities. |
| `tests/` | Cross-domain integration, conformance, security, performance and hardware tests. |
| `schemas/` | Versioned IPC, ABI, manifests, protocols and data contracts. |
| `docs/` | Product specifications, architecture, ADRs, milestones and validation evidence. |
| `infra/` | CI support, development environments and reproducible release engineering. |
| `.github/` | GitHub Actions and repository automation. |

The top-level ownership boundaries are reserved for growth; create implementation folders when they have real source, specifications or build/test responsibility. Do not add placeholder code or duplicate a component across domains.

## Current implementation placement

- Rust workspace: `core/Cargo.toml`; it remains scoped to trusted core until cross-domain Rust packages and dependencies are ready.
- Orbi Fabric host references: `fabric/runtime/`; hardware admission reference: `fabric/hardware/`.
- Platform implementations: `platforms/linux/`, `platforms/x86_64/`, `platforms/sel4/` and `platforms/common/`.
- OS service references: `services/`; Intent Horizon prototype: `apps/intent-horizon/`.
- Engineering history: `docs/engineering/`; product specification: `docs/product/SPECIFICATION.md`.

## Dependency rules

1. `core/` must not depend on concrete hardware/OS backends, UI applications or Fabric transport implementations.
2. `fabric/` depends on versioned core contracts and never bypasses local user authority.
3. `platforms/` implements narrow contracts; platform-specific mechanisms must not leak into common ABI.
4. `services/` use explicit IPC and capability grants.
5. `apps/` call public service/API boundaries and are never trusted authorities.
6. Cross-domain contracts belong in versioned schemas or documented public interfaces.
7. No silent cloud fallback or transfer of private context/authority during Fabric handoff.

## Build and validation

Rust commands run from `core/`:
```bash
cd core
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
bash scripts/validate_milestones_4_8_4_9.sh
```

GitHub Actions separates trusted-core Rust checks from platform/Fabric/service host validation and application manifest checks. A green host test is not proof of hardware security, official Microkit validation, physical boot or production readiness.

## Documentation

- [Product specification](docs/product/SPECIFICATION.md)
- [Repository architecture](docs/REPOSITORY_ARCHITECTURE.md)
- [Engineering milestones and validation reports](docs/engineering/)
- [Hardware portability](docs/engineering/HARDWARE_PORTABILITY_STRATEGY.md)
- [Security status](docs/engineering/SECURITY_STATUS.md)

## Status

This is an experimental architecture and systems prototype. The x86_64 UEFI application is a bootstrap reference, not a complete bootable general-purpose OS. Production Trust Authority, hardware-backed keys, full kernel, drivers, compositor, native services, production Fabric enrollment, multi-device hardware validation and release security review remain distinct engineering gates.
