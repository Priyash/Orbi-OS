# Orbi platform key boundary — milestone 2.9

`orbi-keystore` defines an opaque-key interface for platform signing services. Private key bytes never leave the provider. The API supports key purposes for Context Capsules, capability approvals, device attestation and update manifests.

The wrapper adds a versioned Orbi domain prefix, a purpose tag and a length prefix before signing. This prevents a signature created for one protocol from being replayed as a signature for another protocol.

## Production provider requirements

- Android: hardware-backed Android Keystore / StrongBox where available, with explicit security-level reporting.
- seL4: secure boot root of trust and a board-specific secure element/TEE provider; Microkit does not itself provide hardware key storage.
- iOS companion: Secure Enclave / Keychain implementation for companion-local identity, not a substitute for the Orbi device root of trust.
- Key rotation, key revocation, rollback protection, purpose restrictions and attestation evidence must be enforced by the provider.
- If hardware-backed protection is unavailable, policy must report the downgrade. Restricted operations must not silently fall back to software keys.

The current crate is an interface and domain-separation layer. It rejects software-fallback keys for Trust operations and checks that the provider-reported key purpose/protection matches the requested descriptor. Its test provider is deliberately fake and is not cryptography. No production hardware key provider has been implemented or validated.
