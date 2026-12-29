# Orbi OS — Security and Privacy Model 2.2

## Security objective

Make user intent executable without giving models, agents, skills or compatibility guests ambient authority over the user's devices and data. The privileged trusted computing base must be small, auditable and enforceable by kernel isolation plus deterministic user-space policy.

## Assets

- User identity, authentication factors and cryptographic keys.
- Context Vault source data and derived Context Capsules.
- Capability grants, approval receipts and revocation epochs.
- Intent and Space state, task checkpoints and artifacts.
- Device I/O, accelerators, peer nodes and network egress.
- Audit/provenance metadata and software/model supply chain.

## Threat actors and failure modes

- Malicious or compromised model, planner, worker, skill or renderer.
- Prompt injection in webpages, documents, messages, audio or images.
- Stolen/compromised peer node or remote provider.
- Malicious or buggy driver, DMA-capable device or vendor runtime.
- Stale grants after pause, reboot, migration or revocation.
- Worker crash after an external system committed a side effect.
- Malicious package update, rollback or compromised build dependency.

## Core controls

1. Capability-based kernel isolation and narrow IPC.
2. Trust Authority is the only capability issuer; model output is never authority.
3. Context Vault is the only broad personal-data source reader.
4. Context Capsules are owner-, purpose-, source-, field-, class-, audience- and time-bound.
5. Workers and models have no ambient filesystem/network/device authority by default.
6. Network egress is mediated by a broker enforcing provider, purpose, data class, region and expiry consent.
7. High-impact actions require exact, payload-bound human approval.
8. Revocation epoch and grant expiry are rechecked immediately before a side effect.
9. Task state is durable and idempotent; ambiguous side effects enter `QUARANTINED` until reconciled.
10. Logs contain metadata and provenance only; secret tokens are redacted and zeroised where feasible.

## Capability shape

A grant binds:

`owner, issuer, principal, object_type, object_scope, operation_set, purpose, audience, not_before, expires_at, data_class_max, call/byte_budget, authorization_receipt, revocation_epoch, parent_grant`.

Root issuance requires a trusted verifier to validate an approval/policy receipt against the exact requested grant. Every access resolves the object's classification from a trusted registry or Context Vault; the caller cannot lower the data class by supplying a label. Delegation can only attenuate: child grants cannot increase operations, object scope, time, budget, audience or data-class ceiling. Descendant consumption is settled into ancestor budgets when a grant is revoked or expires. The in-memory Rust implementation is a model of these rules, not yet a cryptographically signed or durable Trust Authority; production must keep the authority actor private in a protected domain and expose only narrow IPC methods.

## Data classification

- `PUBLIC`: intended for unrestricted distribution.
- `PERSONAL`: personal context that still requires purpose and user-authorised access.
- `SENSITIVE`: financial, private communications, precise location and similarly high-impact content.
- `RESTRICTED`: credentials, recovery secrets, security keys and data explicitly marked never-to-leave-device.

Derived data inherits the highest sensitivity of its source inputs unless an explicit declassification rule is approved and audited.

## External side effects and recovery

A lease timeout is an ambiguous state. It does not imply rollback. A worker crash may happen after a payment, message or write is committed by a remote service. Therefore:

`RUNNING -> QUARANTINED -> RECONCILIATION -> READY | COMPLETED | FAILED`.

Only a trusted reconciliation adapter may authorise the final transition, based on downstream idempotency status, transaction lookup or equivalent evidence. A free-form model statement is not evidence.

## seL4 assurance boundary

Formal results for the seL4 kernel apply to specified configurations and assumptions. They do not automatically verify Orbi services, third-party drivers, firmware, DMA engines, accelerators, model runtimes, or hardware. Each such boundary requires its own assurance argument and tests.

## Required adversarial tests

- Attempt capability escalation, replay, audience substitution, cross-space access and expired-grant use.
- Prompt-inject documents and model outputs to request unauthorised actions.
- Revoke capabilities while tasks are queued, running, checkpointed and migrating.
- Crash workers before/during/after non-idempotent side effects; prove quarantine and reconciliation.
- Spoof peer nodes, replay/stale signed attestations, downgrade trust domains and violate region/data-class constraints.
- Fuzz IPC, schemas, manifest parsing, task graphs and migration paths.
- Attempt DMA/shared-memory corruption and cross-domain access on actual target hardware.


## Cloud and peer execution contracts

A cloud approval is a verified contract, not a global cloud toggle. It binds provider, contract ID, purpose, data classes, permitted regions, maximum retention, provider-training prohibition, expiry and the digest of the reviewed terms. The Trust Authority verifies the receipt before constructing a `VerifiedCloudConsent`; the policy decision point checks that the contract remains active at every egress decision. A stale cached approval must not survive revocation. The current Rust traits define the service boundary; production receipt signatures, contract registry and revocation store are not yet implemented.

Peer compute is authorised per peer node, not through a blanket `allow_peers` flag. A verified peer grant binds the peer ID, trust domain, purpose, data class, maximum retention and expiry. The enrollment authority independently verifies the peer's signed hardware/software attestation and revocation. Both grant and attestation must be valid at placement time. Restricted data remains on the origin device and cannot be delegated to peers or cloud.
