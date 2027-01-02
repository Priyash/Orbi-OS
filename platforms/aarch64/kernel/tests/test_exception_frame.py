#!/usr/bin/env python3
"""Structural regression checks for the AArch64 exception entry frame."""
from pathlib import Path

root = Path(__file__).resolve().parents[1]
vectors = (root / "src" / "exception_vectors.S").read_text(encoding="utf-8")
handler = (root / "src" / "exceptions.c").read_text(encoding="utf-8")

assert ".balign 2048" in vectors
assert ".macro VECTOR slot" in vectors
assert "str x0, [sp, #-16]!" in vectors
assert ".space 116" in vectors, "each 3-instruction vector stub must total 128 bytes"
assert vectors.count("    VECTOR ") == 16
assert "sub sp, sp, #256" in vectors
for reg in range(1, 31):
    assert f"x{reg}" in vectors, f"missing general register x{reg} in entry frame"
assert "ldr x9, [sp, #256]" in vectors and "str x9, [sp]" in vectors
assert "mov x1, sp" in vectors
assert "orbi_aarch64_exception_dispatch" in vectors
assert "uint64_t x[31];" in handler
assert "const uint64_t *registers" in handler
assert "orbi_aarch64_last_exception.x[i] = registers[i]" in handler
assert "for (;;) __asm__ volatile(\"wfe\")" in handler
print("AArch64 exception vector register-frame contract: PASS")
