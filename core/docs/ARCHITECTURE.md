# Orbi OS — Architecture Overview

The current architecture is maintained in [`ORBI_OS_ARCHITECTURE_2.1.md`](ORBI_OS_ARCHITECTURE_2.1.md) and [`SPECIFICATION.md`](../SPECIFICATION.md).

Orbi is an **intent-native operating environment**, not an app-first mobile operating system. Its native objects are Intent, Space, Agent, Capability, Context Capsule, Artifact and Compute Node.

Its five cooperating fabrics are:

1. **Intent Fabric** — modality-neutral goals, constraints, dependency graphs and durable Spaces.
2. **Trust Fabric** — identity, purpose-bound Context Capsules, capability issuance/revocation and approvals.
3. **Agent Fabric** — bounded workers, durable scheduling, budgets, checkpoints and reconciliation.
4. **Compute Fabric** — policy-aware placement across the local device, enrolled user-owned peers and explicitly approved cloud providers.
5. **Experience Fabric** — adaptive task workspaces, artifacts, voice/visual surfaces and exact approval experiences.

The security-critical control plane is intended to run on a seL4-backed reference platform. The first demonstrator uses a static Microkit system with a fixed trusted control plane and bounded worker slots. Dynamic agent domains require a separate design using lower-level seL4 APIs.

See [`SEL4_REFERENCE_PLATFORM.md`](SEL4_REFERENCE_PLATFORM.md) for kernel topology and target assumptions.
