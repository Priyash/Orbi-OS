#!/usr/bin/env python3
"""Structural checks for the freestanding Orbi x86_64 kernel artifact."""
from pathlib import Path
import struct
import sys

image = Path(sys.argv[1] if len(sys.argv) > 1 else "build/orbi-kernel.elf").read_bytes()
assert len(image) >= 64, "ELF image is truncated"
header = struct.unpack_from("<16sHHIQQQIHHHHHH", image, 0)
ident, e_type, machine, version, entry, phoff, _shoff, _flags, ehsize, phentsize, phnum, *_ = header
assert ident[:4] == b"\x7fELF", "missing ELF magic"
assert ident[4] == 2 and ident[5] == 1, "expected ELF64 little-endian"
assert e_type == 2 and machine == 62 and version == 1, "expected x86_64 executable ELF"
assert ehsize == 64 and phentsize == 56 and phnum > 0, "unexpected ELF header layout"
assert entry == 0x100000, f"unexpected kernel entry: {entry:#x}"
assert phoff + phentsize * phnum <= len(image), "program header table out of bounds"

loads = []
for index in range(phnum):
    p_type, p_flags, p_offset, p_vaddr, _paddr, p_filesz, p_memsz, p_align = struct.unpack_from(
        "<IIQQQQQQ", image, phoff + index * phentsize
    )
    assert p_offset + p_filesz <= len(image), "segment file range out of bounds"
    if p_type == 1:
        assert p_filesz <= p_memsz, "segment filesz exceeds memsz"
        assert p_align in (0, 1) or (p_align & (p_align - 1)) == 0, "segment alignment is not a power of two"
        assert not (p_flags & 0x1 and p_flags & 0x2), "writable-executable load segment rejected"
        loads.append((p_vaddr, p_vaddr + p_memsz, p_flags))
assert loads, "kernel has no PT_LOAD segments"
assert any(start <= entry < end and flags & 0x1 for start, end, flags in loads), "entry is not in executable segment"
assert b"ORBI_NATIVE_KERNEL_ENTRY_V1\r\n\0" in image, "native entry marker missing"
print(f"Orbi kernel ELF structural validation: PASS ({len(image)} bytes, {len(loads)} PT_LOAD segments)")
