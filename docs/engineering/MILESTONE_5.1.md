# Milestone 5.1 — Native UEFI kernel loader and first kernel entry

**Development boot path: verified. Production trusted boot: blocked by explicit security gates.**

Verified CI run: [Orbi OS CI #340](https://github.com/Priyash/Orbi-OS/actions/runs/52588425607), branch `milestone/5.1-native-uefi-kernel-loader`, revision `3fcae9c2c079974a12eb1aeca1649aa0090f3860`. Both jobs passed, including Rust formatting/tests/Clippy, consolidated host validation, UEFI cross-compilation/linking, manifest and SHA-256 tests, and QEMU/OVMF valid boot plus digest- and Ed25519-tamper rejection.

## Delivered

- Versioned x86_64 static ELF64 kernel image contract with explicit no-relocation policy.
- Python and freestanding C ELF validators reject malformed headers/tables, out-of-bounds ranges, overlaps, dynamic/interpreter images, invalid entry provenance, and W+X segments.
- UEFI Loaded Image and Simple File System integration to open bounded root-volume `KERNEL.ELF` and the fixed-size `KERNEL.MAN` FAT 8.3 manifest.
- PT_LOAD allocation into `EfiLoaderCode`, bounded image reads, BSS zero-fill, and a dedicated 16-page `EfiLoaderData` kernel stack.
- Bounded memory-map capture and four-attempt stale-key `ExitBootServices` retry in the active UEFI path. Only `EFI_INVALID_PARAMETER` triggers a map refresh; after successful exit, the loader makes no further boot-service calls.
- **Handoff ABI v2 (152 bytes)** carries the map key, descriptor metadata, kernel range/entry, memory-map physical address and byte length, plus stack base and size.
- The loader validates every loaded segment and verifies that the memory-map buffer, handoff, kernel segments and stack are owned by the expected loader memory types before leaving firmware.
- The freestanding kernel validates descriptor stride/count/size, physical bounds, sorted non-overlapping descriptors, map/handoff/stack ownership, kernel-entry executable provenance and disjoint ranges before emitting its marker.
- Adversarial C and Rust tests cover malformed map metadata, range overflow, bad descriptor ordering, invalid stack ownership, overlap and invalid entry provenance.
- Freestanding SHA-256 implementation with known-answer tests; a pinned `ed25519-dalek` 2.2.0 no_std verifier is cross-compiled and linked into the UEFI application. The development loader checks manifest image size, ELF entry offset, exact-file digest and Ed25519 signature before loading any kernel segment.
- QEMU/OVMF positive boot requires both loader and kernel markers. Separate negative boots with a corrupted digest and corrupted Ed25519 signature must emit the loader marker but never the native-kernel marker.

## Security boundary — do not weaken

- The production EFI target defaults to `ORBI_DEV_UNSIGNED_BOOT=0` and returns `EFI_SECURITY_VIOLATION` before opening or loading a kernel.
- QEMU uses an explicit development-only build with `ORBI_DEV_UNSIGNED_BOOT=1`. This is not Secure Boot and is not a production trust configuration.
- The development handoff carries the recomputed kernel-file digest. The development manifest signature is verified against a fixed test key; that key is not trusted for production.
- ELF structural validation and memory ownership checks do not authenticate an image.
- The fixed 168-byte manifest is read by the development loader; parser, canonical serializer, SHA-256 and strict Ed25519 verification are integrated. QEMU proves digest and signature tampering cannot reach kernel entry. See `docs/engineering/KERNEL_MANIFEST_V1.md`.
- The development loader verifies integrity and a test-key signature. Production trusted-key resolution, revocation/rotation and persistent hardware-backed rollback are not yet integrated; the development key is not a production trust anchor.

## Remaining production P0 gates

1. Integrate an audited Ed25519 implementation and hardware-rooted trust anchor/key resolver into the active UEFI path.
2. Implement key rotation and revocation semantics with signed trust metadata.
3. Integrate persistent hardware-backed anti-rollback state, including power-loss and failed-boot recovery behavior.
4. Add production-path negative boot tests for bad signature, digest mismatch, revoked key, rollback, malformed manifest and resource exhaustion; each must prove the kernel marker is never reached.
5. Add reproducible production signing, artifact provenance and SBOM verification.
6. Qualify the loader on named physical x86_64 UEFI hardware.

## Scope controls

A passing QEMU run proves the development UEFI-to-kernel entry path under OVMF. It does not prove Secure Boot, hardware-backed anti-rollback, physical-device compatibility, page-table activation, interrupt/timer bring-up, scheduler readiness or production OS readiness. Keep those gates open until independently verified.

## Continuation rules

Continue on `milestone/5.1-native-uefi-kernel-loader` from canonical `main`. Do not open or merge a pull request without explicit authorization.
