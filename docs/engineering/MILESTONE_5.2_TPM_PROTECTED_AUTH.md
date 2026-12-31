# Cross-cutting security workstream — TPM2 protected authorization and production gate

**Status: INCOMPLETE.** TPM2 HMAC-SHA256 and KDFa primitives plus known-answer tests are implemented; StartAuthSession integration, protected NV command authorization, provisioning and hardware qualification remain open. Production boot MUST remain disabled.

**Roadmap numbering:** This is a cross-cutting security gate, not roadmap Milestone 5.2. Roadmap Milestone 5.2 is the AArch64 primary platform and kernel port. The TPM gate remains active across platform milestones until the protected authorization path and hardware qualification are complete.

## Current implementation boundary

The current x86_64 UEFI loader obtains a 32-byte NV authorization value from
`OrbiTpmCounterAuth` and sends it in a TPM password authorization session.
TCG2 `SubmitCommand` does not provide command-channel confidentiality. Firmware
authenticated-write attributes protect updates to the variable; they do not
make the value secret from pre-boot readers. Host codec tests therefore do not
prove a secure production authorization path.

## Required protected-session design

Before production use, replace the password session with a reviewed TPM2 HMAC
session or policy session. The implementation must:

1. Generate a fresh nonceCaller using a qualified entropy source and validate
   nonceTPM returned by `StartAuthSession`.
2. Derive the session key with TPM2 KDFa (SHA-256, label `ATH`) from a
   protected bind authorization or salt; never persist plaintext NV auth in a
   broadly readable EFI variable.
3. Compute cpHash over the exact command code, handle Names and parameters.
4. Construct command HMAC over cpHash, nonceCaller, nonceTPM and session
   attributes with the TPM-specified nonce ordering.
5. Verify response parameterSize, nonceTPM, session attributes and response
   HMAC before accepting any response payload.
6. Use constant-time MAC comparison and zeroize session key, nonces and
   intermediate key material on every exit path.
7. Bind the session to the exact NV index Name and restrict command attributes;
   reject downgrade to password authorization.
8. Define recovery and rotation semantics for interrupted provisioning and
   counter increments. A lost response must be resolved by reading the
   persistent counter, not blindly incrementing again.

## Implemented cryptographic foundation

`platforms/x86_64/uefi/src/tpm2_crypto.c` now provides HMAC-SHA256, TPM2 KDFa with the `ATH` label, bounded context serialization, output-bit masking and explicit temporary-buffer zeroization. Host tests include an RFC 4231 HMAC vector, a deterministic KDFa vector, multi-block derivation, capacity rejection and zeroization checks. These are primitives only: the existing NV counter still uses a password session and does not call them.

## Provisioning and test requirements

- Provisioning must verify TPM manufacturer, firmware identity, NV public area,
  Name, attributes, index and initial counter value before writing config.
- Configuration must be authenticated, device-bound and protected against
  replay, replacement and unauthorized read access.
- CI must run deterministic TPM command transcript vectors and a real TPM2
  integration suite against `swtpm`; physical TPM qualification remains a
  separate release gate.
- Negative tests must cover nonce reuse, malformed StartAuthSession responses,
  KDFa vectors, cpHash/HMAC mismatch, wrong NV Name, session attribute
  downgrade, response tampering, TPM reset, unavailable TPM and power loss
  before/after NV_Increment.

## Release gate

`ORBI_PRODUCTION_BOOT_QUALIFIED` remains zero in all normal build targets.
The TPM check artifact only compile-links gated code and must never be
distributed as a production image. Do not flip the gate until the protected
session, provisioning tool, swtpm suite, independent cryptographic review and
named-device qualification are complete.
