# Orbi OS — Architecture 2.6: Intent-Native Computing Fabric

## 1. Logical component model

```text
INPUT & PRESENCE
  Voice | Vision | Touch | Keyboard | Accessibility | Events
                         |
                    Intent Gateway
                         |
                 Intent Graph Service
                         |
                Space / Continuity Store
                         |
        +----------------+----------------+
        |                                 |
    TRUST PLANE                        EXECUTION PLANE
  Identity & sessions                  Planner workers
  Context Vault                        Agent workers
  Capability Authority                 Skill runtimes
  Policy & consent                     Model runtimes
  Admission controller                 Retrieval connectors
  Audit / provenance                   External tool adapters
        |                                 |
        +----------- Controlled IPC ------+
                         |
                    Compute Fabric
     Local secure node | enrolled peer | approved cloud
                         |
                 Experience Composer
       task-shaped workspace / artifacts / approvals
```

## 2. Core service contracts

### Intent Gateway

Converts each modality into a typed `IntentEnvelope`: stable intent ID, authenticated principal, source modality, objective, constraints, deadline, sensitivity, preferred interaction mode and references to explicitly selected context. It does not provide ambient access to every device sensor.

### Intent Graph Service

Validates a task graph before execution. Nodes have typed inputs/outputs, preconditions, resource ceilings, idempotency requirements and approval boundaries. Model-generated decompositions remain untrusted proposals.

### Space / Continuity Store

Persists user-visible intent, current graph state, artifacts, approved context references, agent execution state and decisions. The first `orbi-space-store` implementation uses owner-scoped SQLite rows, optimistic revisions, idempotent event keys and append-only artifact metadata. The artifact table is keyed by `(owner_id, space_id, artifact_id)` and uses a composite owner/Space foreign key; this prevents same-named Spaces belonging to different owners from cross-linking artifacts. It stores capability references, never raw authority that bypasses expiry or revocation. Device migration re-authenticates and issues new audience-bound grants. See `SPACES_AND_ARTIFACTS.md` for the storage and classification contract.

### Trust Plane

The sole authority for user identity, purpose policy, Context Capsule issuance, capability attenuation/revocation, cloud consent and high-impact approvals. Its APIs return explicit allow/deny decisions and bounded grants. The new `orbi-context-vault` crate prototypes source/field allowlisting and Ed25519-signed capsules; production signing keys and source adapters must remain inside the protected Trust/Context domains. Cloud and peer approvals are wrapped as verified contracts only after a Trust Authority receipt check, and activity is rechecked before every execution placement. The current verifier traits are boundaries with mock tests—not production cryptographic services.

### Agent Runtime

Separates planner from executor. The planner emits a validated graph. Workers receive one node, a minimal context capsule, a capability subset and a resource budget. A worker cannot choose arbitrary network destinations or access the user's general data store.

### Compute Fabric

Performs deterministic placement after Trust Plane classification. Placement is policy constrained; the fastest or cheapest node cannot win if it violates residency or trust requirements.

### Experience Composer

Converts typed artifacts and execution state into adaptive work surfaces. It is a renderer, not an authority. A malicious renderer cannot perform tool actions without a capability-authorised broker request.

## 3. Service and trust-domain separation

| Domain | Trust | Allowed responsibility | Explicitly denied |
|---|---|---|---|
| Kernel / boot integrity | Highest | Isolation, memory, IPC, scheduling primitives | Product policy, model interpretation |
| Trust Authority | High | Identity, consent, capability issue/revoke | Arbitrary tool execution |
| Context Vault | High | Filtered, purpose-limited data release | Open-ended model access |
| Agent supervisor | High | Admission, leases, budgets, lifecycle | Bypassing Trust Authority |
| Agent worker | Untrusted | One bounded task node | Ambient filesystem/network/sensors |
| Model runtime | Untrusted | Inference on supplied payload | Permission decisions, key access |
| Skill adapter | Untrusted by default | Declared typed operations | Self-authorising access |
| Experience renderer | Untrusted | Display/edit user-facing artifacts | Direct privileged resource access |
| Compatibility guest | Low | Legacy workloads | Direct access to Orbi trust stores |

## 4. Compute placement contract

A node can execute a task only when all applicable conditions hold:

`attestation_verified && attestation_current && node_not_revoked && workload_supported && resource_budget_available && data_residency_satisfied && route_consent_valid && artifact_provenance_supported`.

Default order is local device, enrolled user-owned peer, then approved remote provider—but policy may prohibit any of these. Peer compute is not implicitly trusted just because it shares a network. Remote execution receives a minimised payload and a time-bounded task identity, not the user's master credentials. Peer execution requires a verified grant bound to one peer node, purpose, data class, expiry and retention ceiling. Cloud execution requires a verified provider-contract receipt, exact region, retention ceiling, provider-training prohibition, terms digest and a live revocation-status check immediately before egress.

## 5. seL4 reference system

The initial statically described system should separate:

- boot/root task and platform configuration;
- Trust Authority / capability policy domain;
- Context Vault domain;
- agent scheduler/supervisor domain;
- a small, pre-created pool of untrusted agent worker domains;
- model execution domain(s), isolated from user data stores;
- device/network I/O broker domains;
- experience compositor domain.

The protection-domain graph and memory/channel map are explicit build artefacts. The first demonstrator uses a bounded worker pool. A future dynamic-agent design may use direct seL4 APIs; it requires new design review and tests proving object-capability derivation, resource bounds and safe reclamation.

## 6. Cross-domain IPC

The Microkit draft pairs 21 notification channels with 38 directional, one-page shared-memory mailboxes. Each page has exactly one read/write sender and one read-only receiver; Context Vault-to-worker delivery is push-only. `orbi-ipc` provides a bounded v1 frame codec with sequence, task binding, capability reference, data class and payload digest. Notification delivery is only a wake-up signal; the mailbox carries the frame. The codec does not authenticate the sender, issue authority, map memory or implement hardware memory ordering. See `IPC_AND_MAILBOX_PROTOCOL.md`.

## 7. Data-flow rules

- Only Context Vault can read personal source stores.
- Context Vault releases signed, typed, minimised capsules after policy checks; source and field allowlists, owner, agent, purpose, audience, data class, expiry and retention are part of the signed claims.
- Agent workers receive references or bounded payloads, not broad storage handles.
- Every cross-domain call includes caller identity, purpose, object and operation.
- Egress is mediated by a network broker that checks the same consent grant as inference routing.
- Audit events contain stable IDs, decisions, data-class labels and operation references, not raw prompts or private document bodies.

## 8. Failure and recovery

- Trust Authority unavailable: no new privileged action; safe read-only workspace remains available where possible.
- Context Vault unavailable: no substitute direct data access.
- Worker crash before side effect: resume from checkpoint if idempotent.
- Worker crash during/after side effect: quarantine and reconcile with downstream evidence.
- Peer node disappears: revoke its short-lived grants; re-place only after policy and idempotency checks.
- Cloud consent expires: stop new egress; cancel or safely drain in-flight requests according to provider contract.
- Update failure: rollback to a signed known-good image, preserving encrypted user state and monotonic security metadata.

## 9. Build phases

1. Host-side Rust simulation of the Trust/Agent/Compute contracts.
2. seL4 Microkit protection-domain demonstrator on a supported AArch64 board.
3. Context Vault and capability broker integration.
4. Bounded worker-pool execution and model sandbox.
5. Experience shell and native multimodal adapters.
6. Hardware drivers, accelerators, secure updates and compatibility guest.


## 2.3 platform services

The seL4 reference topology now includes a dedicated `clock_service` protection domain for monotonic deadlines and scheduled wakeups. The board timer IRQ is still unassigned pending BSP selection because Microkit itself provides no timer or sleep abstraction. Four worker protection domains are nested under `agent_supervisor` so their faults can be routed to the supervisor. Worker reuse remains disabled until a trusted reset adapter reconstructs private execution state after stopping and revoking the worker.

Context Capsule schema v2 binds every signed capsule to one durable task ID. The host `orbi-worker-lifecycle` state machine quarantines a worker slot if any reset stage fails.


## Clock and event plane (2.4)

A dedicated `clock_service` protection domain delivers monotonic timer and deadline events to `agent_supervisor`. It is a logical service boundary only until the board timer IRQ and BSP are selected. `orbi-clock` contains a board-neutral `BootClock` that creates a fresh boot epoch from a trusted entropy adapter, converts a stable hardware counter to nanoseconds with integer arithmetic, rejects counter regressions, and owns a bounded/cancellable `DeadlineQueue`. Execution leases and timeouts are boot-scoped; a prior-boot lease requires reconciliation. User calendar events use verified wall-clock time. SQLite task-store schema v3 now persists `lease_boot_id` and `lease_expires_monotonic_ns` separately from calendar `due_at`. Claim-time recovery quarantines previous-boot and expired leases before it selects new work. Rust compilation and tests remain pending because the authoring environment lacks the Rust toolchain.

## Trust runtime revocation and worker fencing (2.7)

`orbi-trust-runtime` serializes revocation operations. It persists a journal intent before side effects, snapshots the worker/task/generation set, revokes the kernel capability derivation tree, then requires a stop acknowledgement from every affected worker. Any missing acknowledgement or ambiguous worker inventory results in quarantine. Pending and incomplete revocations are replayed before worker admission after restart. A worker that was stopped is not automatically reusable: the lifecycle service must reconstruct its private address space from a clean verified image and provision a new sender epoch.

Context Vault delivery uses both Ed25519 verification and a live authorization-status lookup on every delivery. This prevents an unexpired but revoked capsule from being treated as currently authorized.


## 2.8 — persistent Trust Authority

The application-level authority decision point is backed by `orbi-capability::SqliteCapabilityAuthority`. It serializes grant issue, delegation, authorization budget consumption, expiry and revocation under SQLite IMMEDIATE transactions. The restore path validates lineage, attenuation, owner epochs and budget reservation invariants before serving any request. `orbi-trust-runtime::DurableTrustBackend` composes that ledger with the platform kernel/supervisor adapter; owner-bound revocation is required, and a mismatched owner must never trigger CNode revocation. This remains a host-side durable authority implementation until the database is placed in a protected Trust domain and a board-specific seL4 backend is validated.
