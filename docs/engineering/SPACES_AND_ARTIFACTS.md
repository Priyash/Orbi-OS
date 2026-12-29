# Orbi OS — Spaces and Artifact Continuity

## Native computing object

A Space is the durable container for an intended outcome. It replaces the app session as the primary unit of continuity. It is not owned by one screen, executable, model or device.

A Space binds:

- one owner and one originating intent;
- an objective and data-class ceiling;
- a revisioned lifecycle;
- typed, immutable artifacts and their content-addressed references;
- a metadata-only event timeline;
- references to task graphs, approvals, capabilities and Context Capsules (integrated in later milestones).

## Lifecycle

`PROPOSED → ACTIVE ↔ AWAITING_APPROVAL / PAUSED → COMPLETED | FAILED | CANCELLED → ARCHIVED`

Transitions are explicit and validated. A completed, failed or cancelled Space can only be archived; it cannot silently resume. Each mutation includes an expected revision and unique event key. A stale writer receives a conflict instead of overwriting newer state. Repeating the same event key is idempotent.

## Artifact integrity and classification

Artifact bytes are held outside the metadata database by a sandboxed content-addressed storage service. The Space store records the SHA-256 digest and a `cas://sha256/<digest>` locator, plus media type, owner, classification and provenance handle.

The current prototype validates the digest format and locator binding but **does not read the blob bytes or recompute the digest**. The storage adapter must verify the bytes before returning a trusted locator. Artifact classification cannot exceed the Space classification ceiling. The service exposes append-only artifact insertion; no artifact-update API exists.

Provenance handles identify the producing intent, agent, tool or user action. The current prototype treats these as opaque handles, not cryptographic attestations. The later Trust Fabric must bind each handle to signed execution receipts and capability decisions.

## Privacy boundaries

The database contains metadata, references and low-sensitivity event codes—not raw documents, voice recordings, prompts, message bodies or model chain-of-thought. Sensitive payloads remain in the Context Vault or encrypted blob store and are released through purpose-bound capsules.

Space records are owner-scoped in every query. This is an application-level boundary in the prototype, not a substitute for seL4 domain isolation or database encryption. Production requires authenticated owner identity, encrypted storage, key rotation, retention enforcement, export and verifiable deletion.

## Current implementation

`crates/orbi-space-store` provides:

- SQLite schema version 1;
- owner-scoped Space creation and retrieval;
- idempotency-key uniqueness per owner;
- optimistic revision checks and monotonic update timestamps;
- validated lifecycle transitions and idempotent event keys;
- append-only artifact metadata with content-address validation;
- data-class ceiling enforcement;
- owner-scoped artifact and event timeline reads.

The Rust source and unit tests are authored but cannot be compiled in the current authoring environment because the Rust toolchain is unavailable. This is a prototype, not a production database service.
