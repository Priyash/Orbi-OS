#!/usr/bin/env python3
from pathlib import Path

source = Path(__file__).resolve().parents[1] / "src" / "mmu_enable.S"
text = source.read_text(encoding="utf-8")

required = [
    "mrs     x5, CurrentEL",
    "cmp     x5, #4",
    "cbz     x0, .Lmmu_fail",
    "tst     x0, #0xfff",
    "and     x5, x2, #0x3f",
    "cmp     x5, #16",
    "ubfx    x5, x2, #14, #2",
    "ubfx    x5, x2, #16, #6",
    "ubfx    x5, x2, #24, #2",
    "ubfx    x5, x2, #30, #2",
    "tbnz    x2, #37, .Lmmu_fail",
    "tbnz    x2, #39, .Lmmu_fail",
    "tbnz    x2, #59, .Lmmu_fail",
    "tbnz    x2, #23, .Lmmu_epd1_ok",
    "mov     x5, #0xff",
    "movz    x5, #0x101d",
    "movk    x5, #0x8, lsl #16",
    "movz    x5, #0x300, lsl #16",
    "cmp     x6, #5",
    "cmp     x7, #6",
    "adr     x5, .Lpa_bits",
    ".byte   32, 36, 40, 42, 44, 48",
    "lsr     x5, x0, #48",
    "and     x5, x3, x4",
    "mrs     x5, id_aa64mmfr0_el1",
    "cmp     x6, x7",
    "ubfx    x7, x5, #28, #4",
    "ldrb    w7, [x5, x6]",
    "orbi_aarch64_mmu_get_hardware_parange",
    "dsb     ishst",
    "msr     mair_el1, x1",
    "msr     tcr_el1, x2",
    "msr     ttbr0_el1, x0",
    "tlbi    vmalle1is",
    "dsb     ish",
    "msr     sctlr_el1, x5",
    "mov     x0, #1",
    ".Lmmu_fail:",
    "mov     x0, #0",
]
for item in required:
    assert item in text, f"missing EL1 MMU guard/operation: {item}"

assert text.index("tlbi    vmalle1is") < text.index("msr     sctlr_el1, x5")
assert text.index(".size orbi_aarch64_mmu_activate_el1") < text.index(".Lpa_bits:")
assert text.index("dsb     ishst") < text.index("msr     mair_el1, x1")
assert text.index("msr     ttbr0_el1, x0") < text.index("tlbi    vmalle1is")
assert "orbi_aarch64_mmu_activate_el1" in text

print("AArch64 EL1 MMU activation assembly contract: PASS")
