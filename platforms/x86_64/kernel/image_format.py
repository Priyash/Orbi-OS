"""Strict host-side validator for Orbi's x86_64 ELF64 kernel image.

The firmware loader must enforce the same rules before allocating/copying PT_LOAD
segments. This module is intentionally a validator, not an ELF execution loader.
"""
from __future__ import annotations

import dataclasses
import struct

ELF_HEADER = struct.Struct("<16sHHIQQQIHHHHHH")
PROGRAM_HEADER = struct.Struct("<IIQQQQQQ")
SECTION_HEADER = struct.Struct("<IIQQQQIIQQ")
MAX_IMAGE_BYTES = 512 * 1024 * 1024
MAX_LOAD_SEGMENTS = 16
PT_LOAD = 1
PT_DYNAMIC = 2
PT_INTERP = 3
PF_X, PF_W, PF_R = 1, 2, 4


class KernelImageError(ValueError):
    pass


@dataclasses.dataclass(frozen=True)
class LoadSegment:
    file_offset: int
    file_size: int
    memory_size: int
    physical_address: int
    virtual_address: int
    flags: int
    alignment: int


@dataclasses.dataclass(frozen=True)
class KernelImage:
    entry: int
    segments: tuple[LoadSegment, ...]
    minimum_address: int
    maximum_address: int


def parse_kernel_image(blob: bytes) -> KernelImage:
    if not isinstance(blob, (bytes, bytearray, memoryview)):
        raise KernelImageError("image must be bytes")
    view = memoryview(blob)
    if len(view) < ELF_HEADER.size or len(view) > MAX_IMAGE_BYTES:
        raise KernelImageError("image size outside supported bounds")
    (ident, etype, machine, version, entry, _phoff, shoff, _flags,
     ehsize, phentsize, phnum, shentsize, shnum, _shstrndx) = ELF_HEADER.unpack_from(view)
    if ident[:4] != b"\x7fELF" or ident[4:7] != bytes((2, 1, 1)):
        raise KernelImageError("expected ELF64 little-endian version 1")
    if etype != 2 or machine != 0x3E or version != 1:
        raise KernelImageError("expected static x86_64 executable")
    if ehsize != ELF_HEADER.size or phentsize != PROGRAM_HEADER.size:
        raise KernelImageError("unsupported ELF header or program-header size")
    if phnum == 0 or phnum > 64:
        raise KernelImageError("program-header count outside bounds")
    ph_end = _phoff + phnum * phentsize
    if _phoff < ehsize or ph_end < _phoff or ph_end > len(view):
        raise KernelImageError("program-header table out of bounds")

    if shnum:
        if shentsize != SECTION_HEADER.size or shoff < ehsize or shoff > len(view) or shnum > 4096 or shnum > (len(view) - shoff) // shentsize:
            raise KernelImageError("section-header table out of bounds")
        for index in range(shnum):
            section = SECTION_HEADER.unpack_from(view, shoff + index * shentsize)
            section_type, section_offset, section_size = section[1], section[4], section[5]
            if section_type in (4, 6, 9):
                raise KernelImageError("relocation and dynamic sections are unsupported")
            if section_type != 8 and (section_offset > len(view) or section_size > len(view) - section_offset):
                raise KernelImageError("section file range out of bounds")
    elif shoff != 0:
        raise KernelImageError("section table offset set with zero section count")

    segments: list[LoadSegment] = []
    for index in range(phnum):
        fields = PROGRAM_HEADER.unpack_from(view, _phoff + index * phentsize)
        p_type, p_flags, p_offset, p_vaddr, p_paddr, p_filesz, p_memsz, p_align = fields
        if p_type in (PT_DYNAMIC, PT_INTERP):
            raise KernelImageError("dynamic linking and interpreters are unsupported")
        if p_type != PT_LOAD:
            continue
        if p_memsz == 0 or p_filesz > p_memsz:
            raise KernelImageError("invalid PT_LOAD sizes")
        if p_offset + p_filesz < p_offset or p_offset + p_filesz > len(view):
            raise KernelImageError("PT_LOAD file range out of bounds")
        if p_paddr == 0 or p_paddr % 4096 != 0 or p_vaddr != p_paddr or p_paddr + p_memsz < p_paddr or p_paddr + p_memsz > (1 << 52):
            raise KernelImageError("PT_LOAD physical range out of bounds")
        if p_vaddr + p_memsz < p_vaddr or p_vaddr + p_memsz > (1 << 52):
            raise KernelImageError("PT_LOAD virtual range out of bounds")
        if p_align not in (0, 1) and (p_align & (p_align - 1) or
                                      (p_vaddr - p_offset) % p_align):
            raise KernelImageError("invalid PT_LOAD alignment")
        if p_flags & PF_W and p_flags & PF_X:
            raise KernelImageError("writable-executable segment rejected")
        if not p_flags & PF_R:
            raise KernelImageError("non-readable load segment rejected")
        segments.append(LoadSegment(p_offset, p_filesz, p_memsz, p_paddr,
                                    p_vaddr, p_flags, p_align))
    if not segments or len(segments) > MAX_LOAD_SEGMENTS:
        raise KernelImageError("load-segment count outside bounds")
    segments.sort(key=lambda s: s.physical_address)
    for left, right in zip(segments, segments[1:]):
        if left.physical_address + left.memory_size > right.physical_address:
            raise KernelImageError("overlapping PT_LOAD physical ranges")
    executable = [s for s in segments
                  if s.flags & PF_X and s.physical_address <= entry <
                  s.physical_address + s.memory_size]
    if len(executable) != 1:
        raise KernelImageError("entry must belong to exactly one executable segment")
    return KernelImage(entry, tuple(segments), segments[0].physical_address,
                       max(s.physical_address + s.memory_size for s in segments))
