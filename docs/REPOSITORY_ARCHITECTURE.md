# Repository Architecture

Status: target ownership architecture for the Orbi OS monorepo.

## Architectural intent

The repository is a multi-domain monorepo. `core/` is the trusted OS foundation, not a container for the whole product. Orbi Fabric is a co-equal pillar with an independent domain root. Hardware/OS backends, privileged services and user-facing applications have separate ownership.

## Canonical layout

```text
Orbi-OS/
├── core/                  # Trusted, platform-independent OS foundation
│   ├── crates/
│   ├── Cargo.toml
│   ├── Cargo.lock
│   └── scripts/
├── fabric/                # Orbi Fabric distributed device layer
│   ├── runtime/
│   └── hardware/
├── platforms/             # OS and hardware-specific backends
│   ├── common/
│   ├── x86_64/uefi/
│   ├── linux/
│   └── sel4/
├── services/              # Privileged OS services
│   ├── agent-os/reference/
│   ├── core/
│   └── updates/
├── apps/                  # Unprivileged user-facing experiences
│   └── intent-horizon/
├── runtimes/              # Agent, inference, worker and compatibility engines
├── sdk/                   # Public APIs and extension contracts
├── tools/                 # Build, simulation and developer utilities
├── tests/                 # Cross-domain integration/conformance/security tests
├── schemas/               # Versioned IPC, ABI, protocol and manifest contracts
├── docs/                  # Product, architecture, ADRs, milestones and evidence
├── infra/                 # CI support and release engineering
└── .github/               # GitHub Actions and repository automation
```

Create a new domain directory when it has owned implementation, a specification or a real build/test responsibility. Do not create placeholder code or duplicate components.

## Domain ownership

- **core:** shared types, clock, IPC primitives, intent validation, policy, capability semantics, scheduling, task/Space persistence, context vault, execution contracts, trust lifecycle, supervisor abstractions and platform-neutral agent runtime.
- **fabric:** node enrollment/identity, discovery, peer protocol, secure transport, placement, leases, checkpoint transfer, Space handoff and device capability catalogue. Board-specific drivers remain in platforms.
- **platforms:** firmware/boot, BSPs, kernel bindings, Linux namespaces/seccomp/cgroups/pidfds, seL4 system descriptions, Android integration and architecture-specific adapters.
- **services:** privileged system functions with narrow IPC/capability boundaries. AgentOS host implementation is a reference service, not part of trusted Rust core.
- **apps:** Intent Horizon, Spaces, Settings and companion surfaces. UI code is untrusted client code and uses service APIs.
- **runtimes:** concrete agent/inference/worker/compatibility engines as they mature. Abstract lifecycle and authorization contracts remain in core.
- **sdk:** supported public developer interfaces only; do not expose internal authority primitives.
- **tools:** generators, simulators, image builders, diagnostics and developer workflows.
- **tests:** cross-domain tests; unit tests stay beside their implementation.
- **schemas:** versioned wire formats and contracts shared across independently built components.
- **docs:** product truth, architecture decisions, milestones, validation evidence and operational guides.
- **infra:** reusable CI/build/release infrastructure. Workflow definitions remain in `.github/workflows/`.

## Dependency direction

```text
apps ───────► services ───────► core contracts
platforms ────────────────────► core contracts
fabric ───────────────────────► core contracts
runtimes ─────────────────────► core contracts + versioned schemas
sdk ──────────────────────────► public APIs + versioned schemas
tests ────────────────────────► public component interfaces
```

1. Core cannot import concrete platforms, app UI, Fabric transport or service implementation.
2. Platform adapters implement contracts; they cannot redefine common semantics.
3. Fabric never transfers blanket permissions, secrets or authority with a Space/workload handoff.
4. Apps do not receive privileged authority by being first-party.
5. Services interact through authenticated, bounded IPC and explicit object capabilities.
6. Cross-domain dependencies must be explicit and versioned. Avoid circular dependencies and filesystem-relative imports across domains.
7. No component may silently route private/local-only inference or context to cloud.

## Rust workspace strategy

The Rust workspace remains at `core/Cargo.toml` for this migration. Do not introduce a root workspace until Fabric/platform/service Rust packages exist and dependency ownership is settled. Later add a root virtual workspace with explicit members, shared version/lint/dependency policy and one lockfile after verifying package roots and path dependencies.

## CI ownership

- **core-rust:** stable toolchain, rustfmt, locked workspace tests and Clippy from `core/`.
- **platform/service validation:** Python regression suites, native C helper, UEFI image reproducibility, seL4 structural preflight and structural validation.
- **application validation:** JavaScript syntax and JSON manifests from `apps/intent-horizon/`.
- Path filters cover every domain, docs and workflow changes; manual workflow dispatch runs full validation.
- Required checks must be green before merging. CI does not replace physical hardware, secure boot, official Microkit or security audit evidence.

## Migration map

| Previous location | New owner |
|---|---|
| `core/crates/**`, Cargo files, toolchain and scripts | `core/**` (retained) |
| `core/platform/orbi-fabric/**` | `fabric/runtime/**` |
| `core/platform/hardware-fabric/**` | `fabric/hardware/**` |
| `core/platform/linux-sandbox/**` | `platforms/linux/sandbox/**` |
| `core/platform/linux-supervisor/**` | `platforms/linux/supervisor/**` |
| `core/platform/uefi-boot/**` | `platforms/x86_64/uefi/**` |
| `core/platform/kernel-boot/**`, `platform-runtime/**` | `platforms/common/**` |
| `core/platform/sel4/**` | `platforms/sel4/**` |
| `core/platform/agent-runtime/**` | `services/agent-os/reference/**` |
| `core/platform/os-services/**` | `services/core/**` |
| `core/platform/update/**` | `services/updates/**` |
| `core/platform/shell/**`, React Native prototype | `apps/intent-horizon/**` |
| `core/docs/**` | `docs/engineering/**` |
| `core/SPECIFICATION.md` | `docs/product/SPECIFICATION.md` |

Moves preserve source contents and executable modes. Generated UEFI build outputs and tracked macOS metadata are removed; reproducible build sources remain. Firmware binaries/images are CI/release artifacts, not source.

## Acceptance criteria

- All 21 Rust crates, manifests, lockfile and toolchain remain intact.
- Milestone and validation documents are retained under `docs/engineering/`.
- Every former platform/service source and test has one new owner.
- Validation scripts and structural checks point to new paths.
- CI runs core Rust and platform/service/application checks independently.
- No merge until updated CI executes successfully and path references are audited.
- Update the authorized integration PR in place; do not create another PR.
