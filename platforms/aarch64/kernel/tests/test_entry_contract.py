#!/usr/bin/env python3
"""Regression checks for the AArch64 kernel entry ABI guards."""
from pathlib import Path

root = Path(__file__).resolve().parents[1]
source = (root / "src" / "entry.S").read_text(encoding="utf-8")

el_guard = source.index("mrs x9, CurrentEL")
el_compare = source.index("cmp x9, #4", el_guard)
el_reject = source.index("b.ne .Lhalt", el_compare)
stack_read = source.index("mov x9, sp", el_reject)
stack_test = source.index("tst x9, #15", stack_read)
stack_reject = source.index("b.ne .Lhalt", stack_test)
first_call = source.index("bl orbi_aarch64_validate_handoff")

assert el_guard < el_compare < el_reject < stack_read < stack_test < stack_reject < first_call, (
    "EL1 and stack-alignment checks must precede all C calls"
)
assert source.index("msr daifset, #0xf") < el_guard, (
    "mask asynchronous exceptions before inspecting the entry contract"
)
assert "bl orbi_aarch64_install_vectors" in source
assert "wfe" in source and "b 1b" in source, "failure path must remain fail-stop"
print("AArch64 kernel entry EL1 and stack ABI guards: PASS")
