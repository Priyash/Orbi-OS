#!/usr/bin/env python3
import pathlib
import struct
import sys


def require(condition: bool, message: str) -> None:
    if not condition:
        raise SystemExit(f"ARM64 UEFI PE validation failed: {message}")


def main() -> None:
    require(len(sys.argv) == 2, "usage: test_uefi_pe.py BOOTAA64.EFI")
    data = pathlib.Path(sys.argv[1]).read_bytes()
    require(len(data) >= 0x100, "truncated EFI image")
    require(data[:2] == b"MZ", "missing DOS/PE signature")
    pe_offset = struct.unpack_from("<I", data, 0x3C)[0]
    require(pe_offset >= 0x40 and pe_offset + 24 <= len(data), "invalid PE header offset")
    require(data[pe_offset:pe_offset + 4] == b"PE\0\0", "missing PE signature")
    machine, section_count, _, _, _, optional_size, characteristics = struct.unpack_from(
        "<HHIIIHH", data, pe_offset + 4
    )
    require(machine == 0xAA64, f"wrong COFF machine 0x{machine:04x}; expected ARM64")
    require(0 < section_count <= 96, "invalid section count")
    optional = pe_offset + 24
    require(optional_size >= 70 and optional + optional_size <= len(data),
            "truncated optional header")
    magic = struct.unpack_from("<H", data, optional)[0]
    require(magic == 0x20B, f"expected PE32+ optional header, got 0x{magic:04x}")
    entry_rva = struct.unpack_from("<I", data, optional + 16)[0]
    subsystem = struct.unpack_from("<H", data, optional + 68)[0]
    require(entry_rva != 0, "zero entry point")
    require(subsystem == 10, f"expected EFI application subsystem 10, got {subsystem}")
    section_table = optional + optional_size
    require(section_table + section_count * 40 <= len(data), "truncated section table")
    require(characteristics & 0x0002, "image is not marked executable")
    print("ARM64 UEFI PE32+ image validation: PASS")


if __name__ == "__main__":
    main()
