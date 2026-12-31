#!/usr/bin/env python3
"""Verify the privileged AArch64 TLB callback remains fail-closed and ordered."""
from pathlib import Path

root = Path(__file__).resolve().parents[1]
asm = (root / "src/mmu_enable.S").read_text()
mmu = (root / "src/mmu.c").read_text()
header = (root / "src/mmu.h").read_text()

callback = asm.split("orbi_aarch64_mmu_tlbi_callback:", 1)[1].split(
    ".size orbi_aarch64_mmu_tlbi_callback", 1
)[0]
ops = [line.strip().split()[0] for line in callback.splitlines()
       if line.strip() and not line.lstrip().startswith("/*")]
assert ops[:6] == ["dsb", "lsr", "tlbi", "dsb", "isb", "ret"], ops
assert "tlbi    vaae1is, x1" in callback
assert "context->invalidate(context->invalidate_context, virtual_address)" in mmu
assert "orbi_aarch64_mmu_unmap_page" in header
assert "Intermediate tables are intentionally retained" in header
assert "orbi_aarch64_mmu_tlbi_callback" in header
print("AArch64 per-page TLB invalidation source contract: PASS")
