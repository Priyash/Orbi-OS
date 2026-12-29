# Validation report — Orbi OS 2.8

Date: 2026-12-28

## Changes

- Added `SqliteCapabilityAuthority` to `orbi-capability`.
- Persisted grant lineage, scopes, operations, data-class ceilings, time windows, budgets, usage, reservations, explicit revocation and owner epochs.
- Wrapped all state mutations and budget consumption in SQLite IMMEDIATE transactions.
- Added restore-time validation of grant lineage, attenuation and budget invariants.
- Added `Denial::AuthorityUnavailable` so storage failures fail closed distinctly from ordinary policy denials.
- Added `DurableTrustBackend` to connect application-ledger revocation to the Trust Runtime coordinator.
- Added reopen/revocation/owner-epoch and coordinator composition tests.
- Added a two-connection budget test to prevent double-spending persisted call limits.
- Added owner-scoped revocation checks so a mismatched owner cannot trigger kernel revocation of another principal's grant.

## Executed checks

- Python SQLite smoke test: schema creation, parent/child foreign-key relationship and deferred transactional snapshot replacement passed.
- Source-level review of the new SQL column/parameter count and crate dependency paths completed.

## Not executed

- Rust compilation, unit tests, rustfmt and Clippy: toolchain unavailable (`cargo`, `rustc`, `rustfmt` not found).
- Official Microkit build or seL4 boot.
- Real CNode revocation, worker fencing, hardware-backed key storage or power-loss testing.

## Status

**Authored implementation; Rust build and test verification pending.** Do not treat this milestone as production validated until the Rust CI gate and platform integration gates pass.
