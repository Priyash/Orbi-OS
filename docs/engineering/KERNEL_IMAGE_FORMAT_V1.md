# Orbi x86_64 kernel image format v1

Status: host-side ELF64 contract implemented; firmware loader integration remains
in progress. This document is not evidence of authenticated boot.

## Container

Version 1 uses a static ELF64 little-endian executable for machine
`EM_X86_64`. The firmware loader accepts only `ET_EXEC`, ELF version 1,
64-byte ELF headers and 56-byte program headers. It loads only bounded
`PT_LOAD` segments. `PT_INTERP`, `PT_DYNAMIC`, dynamic relocations,
shared objects, and writable-executable segments are rejected.

The current kernel is linked at 1 MiB. Physical load addresses are the
`p_paddr` values in the program headers; the loader must reserve each complete
memory range as EFI LoaderCode or EFI LoaderData before copying. Segment file
ranges must fit in the image, `p_filesz <= p_memsz`, and zero-fill extends
from `p_filesz` to `p_memsz`. Load segments may not overlap. The entry point
must lie in exactly one executable segment.

## Relocation model

Version 1 has no relocation support. The image is linked for its declared
physical addresses and must be loaded at those addresses. Any relocation or
dynamic-linking metadata is unsupported and must fail closed. A future
relocatable format requires a new version and explicit relocation allowlist.

## Entry ABI

The current entry ABI is x86_64 SysV register convention:
- `RDI`: pointer to the 120-byte `ORBIHOF1` v1 handoff.
- `RSI`: handoff structure size (120).
- `RSP`: dedicated loader-allocated stack, 16-byte aligned at entry.
- Interrupts are disabled; direction flag is clear.
- No UEFI boot services are available after entry.
- The loader must preserve the handoff and kernel image pages for kernel use.

The initial assembly entry checks the fixed header and emits a serial marker.
It does not yet validate all map ranges itself or initialize paging.

## Security boundary

The host parser enforces structural bounds and W^X. Structural validity is
not authenticity. SHA-256 digest matching alone is not a signature. Until a
production signature verifier, trusted key source, and persistent
anti-rollback counter are integrated, the firmware must not describe this
development path as Secure Boot or production trusted boot.
