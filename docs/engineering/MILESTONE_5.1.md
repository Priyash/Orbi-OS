# Milestone 5.1 — Native UEFI kernel loader and first kernel entry

**Status:** In progress — UEFI file loading, strict ELF validation, loader-owned segment allocation, stack allocation, final memory-map ownership checks and bounded firmware-exit handoff are implemented. A development-only unsigned build is wired for QEMU evidence. Production trusted boot is deliberately fail-closed and remains blocked pending signature verification and persistent rollback protection. QEMU execution has not yet been verified by the current CI run.

## Implemented in this sequence

- ELF64 x86_64 static image v1 contract and explicit no-relocation policy.
- Host-side Python parser and freestanding C parser; both reject malformed tables, out-of-bounds ranges, overlaps, dynamic/interpreter images, invalid entry provenance and W+X segments.
- UEFI loaded-image and Simple File System protocol use to open and read bounded root-volume `KERNEL.ELF`.
- Segment allocation at declared physical addresses using `EfiLoaderCode`, bounded file reads, zero-fill of BSS and a dedicated 16-page `EfiLoaderData` stack.
- Final memory-map capture with bounded four-attempt stale-key retry; kernel and stack allocations are checked against loader-owned memory descriptors before firmware exit.
- Immediate assembly transfer after successful `ExitBootServices`; no UEFI boot-service call follows success.
- QEMU development image packages both `BOOTX64.EFI` and `KERNEL.ELF`; the smoke test requires the native kernel serial marker, not merely a firmware-entry marker.
- CI retains the QEMU serial log, ELF, EFI binary and FAT image as an evidence artifact.

## Security boundary — do not weaken

- The default production EFI target compiles with unsigned boot disabled and returns a security violation before loading an image.
- The QEMU target explicitly defines `ORBI_DEV_UNSIGNED_BOOT=1`. This is a development-only bypass, not Secure Boot and not a production boot configuration.
- The development handoff digest remains zero; it is not presented as authenticated.
- A production signature verifier, trusted key resolver, key revocation/rotation policy and persistent hardware-backed anti-rollback are still required.
- ELF structural validation is not image authenticity.
- The loader currently supports only static ELF64 ET_EXEC images with no relocations, interpreter or dynamic section.
- Physical-device boot and platform firmware qualification remain separate gates.

## Verification criteria

CI must pass Rust and host regression suites, both kernel parsers, UEFI PE/FAT image inspection and QEMU/OVMF execution with `ORBI_NATIVE_KERNEL_ENTRY_V1` observed. A QEMU pass demonstrates this development boot path only; it does not satisfy production trusted-boot requirements.

## Remaining P0 gates

1. Integrate a reviewed production-grade signature implementation and immutable/secure trust anchor.
2. Integrate persistent monotonic rollback state with defined recovery and update semantics.
3. Validate full handoff memory-map metadata and pointer provenance inside the kernel before use.
4. Prove negative boot cases (bad signature, digest mismatch, rollback, malformed ELF, allocation failure and stale map key) never reach kernel entry.
5. Add production signing, SBOM/provenance and reproducible artifact validation.

## Definition of done

The development boot path is considered proven only after QEMU/OVMF reaches the native kernel marker and all negative structural/loader tests pass. Production trusted boot is not complete until signature authentication and persistent anti-rollback are implemented and verified. Do not label Orbi OS production-ready from this milestone.

## Execution rule

Continue on `milestone/5.1-native-uefi-kernel-loader`, based on canonical `main`. Do not open or merge a PR without explicit authorization.
