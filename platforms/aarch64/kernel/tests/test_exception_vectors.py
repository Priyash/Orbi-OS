#!/usr/bin/env python3
"""Verify the linked AArch64 EL1 vector table has architectural layout."""
import re
import subprocess
import sys

if len(sys.argv) != 2:
    raise SystemExit("usage: test_exception_vectors.py KERNEL.ELF")
elf = sys.argv[1]
sections = subprocess.run(["readelf", "-SW", elf], check=True, text=True,
                          capture_output=True).stdout
line = next((row for row in sections.splitlines()
             if re.search(r"\s\.vectors\s", row)), None)
if line is None:
    raise SystemExit("missing .vectors section")
fields = line.split()
# readelf -SW: [Nr] Name Type Address Off Size ES Flg Lk Inf Al
if len(fields) < 11:
    raise SystemExit("unrecognized readelf section row: " + line)
size = int(fields[6], 16)
alignment = int(fields[-1], 10)
if size != 2048 or alignment < 2048:
    raise SystemExit(f"invalid vector table size/alignment: {size}/{alignment}")
symbols = subprocess.run(["readelf", "-sW", elf], check=True, text=True,
                         capture_output=True).stdout
if not re.search(r"\b2048\s+FUNC\s+GLOBAL\s+DEFAULT\s+\d+\s+orbi_aarch64_vectors\b", symbols):
    raise SystemExit("missing global vector-table symbol with 2048-byte size")
print("AArch64 EL1 vector table: 16 slots, 2 KiB size/alignment PASS")
