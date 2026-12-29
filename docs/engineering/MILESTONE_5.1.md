# Milestone 5.1 — Native UEFI kernel loader and first kernel entry

**Development boot path: verified. Production trusted boot: blocked by explicit security gates.**

Verified CI run: [Orbi OS CI #312](https://github.com/Priyash/Orbi-OS/actions/runs/52582725314), branch `milestone/5.1-native-uefi-kernel-loader`, revision `6f93ed9203cc78ee276bd89899622fcb1c47177c`. Both CI jobs passed, including Rust formatting/tests/Clippy, consolidated host validation, kernel build, UEFI image tests (including the new manifest parser), and QEMU/OVMF.

## Delivered

- Versioned x86_64 static ELF64 kernel image contract with explicit no-relocation policy.
- Python and freestanding C ELF validators reject malformed headers/tables, out-of-bounds ranges, overlaps, dynamic/interpreter images, invalid entry provenance, and W+X segments.
- UEFI Loaded Image and Simple File System protocol integration to open bounded root-volume `KERNEL.ELF`.
- PT_LOAD allocation into `EfiLoaderCode`, bounded image reads, BSS zero-fill, and a dedicated 16-page `EfiLoaderData` kernel stack.
- Bounded memory-map capture and four-attempt stale-key `ExitBootServices` retry in the active UEFI path. Only `EFI_INVALID_PARAMETER` triggers a map refresh; after successful exit, the loader makes no further boot-service calls.
- **Handoff ABI v2 (152 bytes)** carries the map key, descriptor metadata, kernel range/entry, memory-map physical address and byte length, plus stack base and size.
- The loader validates every loaded segment and verifies that the memory-map buffer, handoff, kernel segments and stack are owned by the expected loader memory types before leaving firmware.
- The freestanding kernel validates descriptor stride/count/size, physical bounds, sorted non-overlapping descriptors, map/handoff/stack ownership, kernel-entry executable provenance and disjoint ranges before emitting its marker.
- Adversarial C and Rust tests cover malformed map metadata, range overflow, bad descriptor ordering, invalid stack ownership, overlap and invalid entry provenance.
- QEMU/OVMF smoke test requires **both** `ORBI_UEFI_LOADER_ENTRY_V1` and `ORBI_NATIVE_KERNEL_ENTRY_V1`. CI retains serial output and boot artifacts.

## Security boundary — do not weaken

- The production EFI target defaults to `ORBI_DEV_UNSIGNED_BOOT=0` and returns `EFI_SECURITY_VIOLATION` before opening or loading a kernel.
- QEMU uses an explicit development-only build with `ORBI_DEV_UNSIGNED_BOOT=1`. This is not Secure Boot and is not a production trust configuration.
- The development handoff digest is zero and is not represented as authenticated.
- ELF structural validation and memory ownership checks do not authenticate an image.
- A fixed 168-byte little-endian kernel-manifest v1 parser and 110-byte canonical signature-message serializer are compiled into the EFI images and covered by adversarial C host tests. See `docs/engineering/KERNEL_MANIFEST_V1.md`.
- The manifest parser is not yet called by the active UEFI loader. The Rust signed-manifest verifier and two-phase rollback interfaces remain contracts; the test verifier is not a production cryptographic implementation.

## Remaining production P0 gates

1. Wire the manifest read/parse and image digest verification into the active UEFI path; integrate an audited Ed25519 implementation and hardware-rooted trust anchor/key resolver.
2. Implement key rotation and revocation semantics with signed trust metadata.
3. Integrate persistent hardware-backed anti-rollback state, including power-loss and failed-boot recovery behavior.
4. Add production-path negative boot tests for bad signature, digest mismatch, revoked key, rollback, malformed manifest and resource exhaustion; each must prove the kernel marker is never reached.
5. Add reproducible production signing, artifact provenance and SBOM verification.
6. Qualify the loader on named physical x86_64 UEFI hardware.

## Scope controls

A passing QEMU run proves the development UEFI-to-kernel entry path under OVMF. It does not prove Secure Boot, hardware-backed anti-rollback, physical-device compatibility, page-table activation, interrupt/timer bring-up, scheduler readiness or production OS readiness. Keep those gates open until independently verified.

## Continuation rules

Continue on `milestone/5.1-native-uefi-kernel-loader` from canonical `main`. Do not open or merge a pull request without explicit authorization.
