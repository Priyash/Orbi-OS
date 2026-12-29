# Milestone 3.1 — signed worker profiles

## Security contract

The execution harness now has a production constructor that accepts only a `SignedHarnessProfile`. Its Ed25519 verifier:

- Resolves a key ID through `TrustedProfileKeyResolver`; worker-controlled keys are not accepted.
- Verifies an Ed25519 signature using `ed25519-dalek`.
- Uses the domain-separated prefix `ORBI-EXECUTION-PROFILE-V1`.
- Canonically encodes task, worker, workspace, data-class ceiling, file/network access, quotas, expiry and executable allowlist.
- Sorts executable grants before encoding so their input order cannot change the signed meaning.
- Rejects unknown/revoked keys (the platform resolver must enforce revocation), future issue times, expired profiles and profiles exceeding the configured maximum lifetime.
- Rejects unsigned profile construction in production. The old injectable-verifier constructor exists only under `cfg(test)`.

The signature binds every policy-bearing profile field. Changing an executable, workspace, quota, network mode, data-class ceiling or expiry invalidates the signature.

## Key management boundary

`TrustedProfileKeyResolver` is an interface, not a key store. Production must resolve supervisor public keys from the verified boot trust database / platform keystore and apply key rotation, revocation and rollback protection. Signing private keys must remain in the platform keystore; they must never be exposed to model workers.

## Validation status

Rust tests were authored for signature verification, profile tampering, expiry and unsigned rejection. They are **not executed** because this environment has no `rustc`/`cargo` and package network access is unavailable. Python structural checks can confirm workspace wiring, not Rust type correctness.

## Trusted time

The harness receives a `TrustedClock` supplied by the supervisor/platform. It uses this clock both when accepting a signed profile and immediately before every operation. `HarnessRequest.now_unix` is not trusted or used for authorization. If the trusted clock is unavailable, the operation fails closed. This prevents a worker from rolling back its timestamp to extend an expired profile or grant.
