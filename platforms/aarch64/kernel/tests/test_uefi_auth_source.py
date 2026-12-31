#!/usr/bin/env python3
"""Fail-closed source contract for the AArch64 UEFI authentication boundary."""
from pathlib import Path

source = (Path(__file__).resolve().parents[2] / "uefi" / "src" / "bootaa64.c").read_text()


def require(condition: bool, message: str) -> None:
    if not condition:
        raise SystemExit(f"AArch64 UEFI authentication contract failed: {message}")


auth_start = source.index("static int authenticate_kernel_manifest(")
auth_end = source.index("\nstatic int allocate_at(", auth_start)
auth = source[auth_start:auth_end]
require("orbi_kernel_manifest_parse_arch" in auth and
        "ORBI_KERNEL_ARCH_AARCH64" in auth,
        "manifest must be parsed for the exact AArch64 machine")
require("manifest.entry_offset!=elf->entry-elf->minimum_address" in auth,
        "signed manifest must bind the validated ELF entry offset")
require("manifest.image_size!=(uint64_t)kernel_bytes" in auth,
        "manifest must bind the exact kernel file length")
require("orbi_sha256(kernel,(size_t)kernel_bytes,digest)" in auth and
        "manifest.image_sha256[i]" in auth,
        "kernel bytes must match the signed SHA-256 digest")
require("orbi_trust_store_lookup" in auth and "orbi_ed25519_verify" in auth,
        "key lookup and strict Ed25519 verification are mandatory")

main_start = source.index("EFI_STATUS EFIAPI efi_main(")
main = source[main_start:]
elf_check = main.index("orbi_aarch64_elf64_validate(")
trust_load = main.index("load_authenticated_trust_store(")
manifest_verify = main.index("authenticate_kernel_manifest(")
segment_load = main.index("orbi_aarch64_elf64_load(")
require(elf_check < trust_load < manifest_verify < segment_load,
        "validate ELF and authenticate manifest before any PT_LOAD allocation")
require("g_bs->FreePool(kernel);\n    return EFI_SECURITY_VIOLATION;" in main[manifest_verify:segment_load],
        "production path must remain fail-closed after authentication until rollback/MMU gates")
require("#if !ORBI_AARCH64_IDENTITY_MAP_HANDOFF" in main,
        "kernel transfer must remain disabled until MMU handoff proof")
require("ORBI_AARCH64_DEV_UNSIGNED_BOOT" in source,
        "unsigned path must remain an explicit development-only build choice")

print("AArch64 UEFI authentication source contract: PASS")
