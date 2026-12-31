#!/usr/bin/env python3
"""Structural regression checks for the fail-closed AArch64 UEFI auth path."""
from pathlib import Path

source = (Path(__file__).resolve().parents[2] / "uefi" / "src" / "bootaa64.c").read_text()

required = (
    "orbi_trust_store_policy_valid",
    "orbi_trust_store_parse",
    "orbi_trust_store_lookup",
    "ORBI_KERNEL_ARCH_AARCH64",
    "orbi_kernel_manifest_parse_arch",
    "orbi_kernel_manifest_canonical_message",
    "orbi_sha256(kernel",
    "orbi_ed25519_verify(key, message, signature)",
    "manifest.entry_offset!=elf->entry-elf->minimum_address",
)
for token in required:
    assert token in source, f"missing authenticated-loader requirement: {token}"

elf_validation = source.index("if (!orbi_aarch64_elf64_validate(kernel, kernel_bytes, &elf))")
auth_start = source.index("if (!load_authenticated_trust_store(system, &trust_store)")
segment_load = source.index("orbi_aarch64_elf64_load(kernel, kernel_bytes, &elf, &load_ops)")
assert elf_validation < auth_start < segment_load, "authentication must precede PT_LOAD allocation"

auth_guard = source.rfind("#if !ORBI_AARCH64_DEV_UNSIGNED_BOOT", 0, auth_start)
auth_end = source.index("#endif", auth_start)
assert auth_guard >= 0 and auth_end > auth_start, "secure path must be excluded from unsigned dev boot"
assert source[auth_end:segment_load].count("return EFI_SECURITY_VIOLATION;") >= 1, (
    "production path must remain fail-closed until rollback and MMU gates are qualified"
)
print("AArch64 authenticated UEFI loader ordering and fail-closed policy: PASS")
