# Orbi OS Trust Runtime 2.8 — durable capability authority

## Objective

Close the application-level authority persistence gap and make the revocation coordinator use the same durable capability ledger that admits tool and resource operations.

## Delivered in this increment

### 1. SQLite-backed capability authority

`orbi-capability::SqliteCapabilityAuthority` persists:

- Root and delegated capability grants.
- Owner-wide revocation epochs.
- Exact object scope or canonical namespace prefix.
- Principal, issuer, audience, purpose and data-class ceiling.
- Allowed operations and validity window.
- Call/byte budgets, consumed usage and reserved child budgets.
- Parent/child grant lineage and explicit revocation state.

Each mutation runs under a SQLite `BEGIN IMMEDIATE` transaction. Authorization and budget consumption occur in the same transaction, so two broker processes cannot both observe and spend the same remaining budget. Failed authorization or persistence rolls back the transaction. A persistence failure returns `Denial::AuthorityUnavailable`; it does not grant access.

The store uses WAL and `synchronous=FULL`, and schema version 1 is explicitly recorded in `PRAGMA user_version`; unknown future versions fail closed rather than being interpreted as the current layout. The current host implementation rewrites a validated snapshot inside each transaction. This favors a simple, reviewable atomicity model for the early bounded grant set; it must be benchmarked and may be replaced by normalized incremental writes before large-scale deployment. The database is still required to live inside the protected Trust service domain, on storage with appropriate durability and access controls. SQLite alone does not protect against a privileged attacker rewriting the database.

### 2. Restore-time integrity validation

On every authority load, persisted rows are treated as untrusted input. The loader rejects:

- Invalid scope encodings, unknown operations or data classes.
- Broken parent references, self-parenting and lineage deeper than 32.
- Parent/child owner, issuer, audience, purpose, object type, operation, scope, time-window or data-class violations.
- Child grants whose parent is revoked while the child remains active.
- Usage plus reserved budgets exceeding the grant ceiling.
- A mismatch between a parent's reserved budget and the sum of its active direct children.
- A grant revocation epoch newer than the persisted owner epoch.

Any such condition fails closed with `CorruptPersistentState`.

### 3. Durable revocation integration

`orbi-trust-runtime::DurableTrustBackend` composes the persistent capability ledger with the platform-specific kernel/supervisor backend. Its `revoke_application_grant` implementation is no longer an optional convention: it calls `SqliteCapabilityAuthority::revoke_grant_for_owner` before the coordinator proceeds to kernel CNode revocation and worker fencing. Owner mismatch is treated as an authorization failure and MUST NOT trigger kernel revocation of another owner's grant. Storage/integrity failure remains fail-closed: the coordinator attempts kernel revocation and quarantines the worker pool.

The platform adapter remains responsible for real seL4 CNode operations, worker inventory, stop acknowledgements, and quarantine. The host implementation does not claim to perform those kernel operations.

## Test coverage added

- Root and child grants survive closing and reopening the SQLite store.
- Child usage is persisted and settled to its parent on revocation.
- Explicit grant revocation survives restart.
- Owner-wide revocation epoch survives restart and invalidates old grants.
- Trust revocation coordinator invokes the durable application ledger before platform revocation/fencing.
- Owner mismatch is rejected before kernel revocation; a regression test verifies no platform call occurs.

## Verification boundary

The Rust unit tests are authored but were not executed in this environment because `cargo`, `rustc`, and `rustfmt` are unavailable. The SQLite schema, foreign-key behavior, deferred snapshot replacement, and transactional pattern were smoke-tested with Python's SQLite runtime. This is not a substitute for Rust compilation or execution of the crate tests.

## Remaining production requirements

- Execute `cargo fmt --check`, `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` in a Rust-enabled CI runner.
- Add schema migration/version management before shipping persistent user data.
- Protect the Trust database with the platform's storage isolation, integrity controls and key lifecycle.
- Add signed authorization records backed by hardware-protected keys; the `GrantAuthorizationVerifier` remains an injected trusted boundary.
- Add concurrency, process-crash and power-loss tests against the actual target filesystem.
- Implement and test the seL4 CNode and supervisor adapters on the selected board/BSP.
