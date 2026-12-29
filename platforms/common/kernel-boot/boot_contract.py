"""Host-side validation of the Orbi kernel handoff contract.

This module is a deterministic contract/reference, not a UEFI loader or kernel.
It validates the metadata a future native loader must establish before handoff.
"""
from __future__ import annotations

from dataclasses import dataclass
from enum import Enum
import hashlib
import re

MAX_MEMORY_RANGES = 256
MAX_KERNEL_BYTES = 512 * 1024 * 1024
MAX_PHYSICAL_ADDRESS = (1 << 52) - 1
_DIGEST = re.compile(r"^[0-9a-f]{64}$")


class BootContractError(ValueError):
    pass


class MemoryKind(str, Enum):
    USABLE = "usable"
    LOADER = "loader"
    RESERVED = "reserved"
    FIRMWARE = "firmware"
    MMIO = "mmio"
    ACPI_RECLAIMABLE = "acpi_reclaimable"
    ACPI_NVS = "acpi_nvs"


@dataclass(frozen=True, order=True)
class MemoryRange:
    base: int
    length: int
    kind: MemoryKind

    @property
    def end(self) -> int:
        return self.base + self.length


@dataclass(frozen=True)
class KernelImage:
    physical_base: int
    byte_length: int
    entry_offset: int
    sha256: str
    architecture: str = "x86_64"

    def validate(self) -> None:
        if self.architecture != "x86_64":
            raise BootContractError("kernel architecture mismatch")
        if self.physical_base <= 0 or self.byte_length <= 0 or self.byte_length > MAX_KERNEL_BYTES:
            raise BootContractError("kernel image bounds invalid")
        if self.physical_base + self.byte_length - 1 > MAX_PHYSICAL_ADDRESS:
            raise BootContractError("kernel image exceeds physical address width")
        if not 0 <= self.entry_offset < self.byte_length:
            raise BootContractError("kernel entry is outside image")
        if not _DIGEST.fullmatch(self.sha256):
            raise BootContractError("kernel digest must be lowercase SHA-256")

    def verify_bytes(self, image: bytes) -> None:
        self.validate()
        if len(image) != self.byte_length:
            raise BootContractError("kernel byte length mismatch")
        if hashlib.sha256(image).hexdigest() != self.sha256:
            raise BootContractError("kernel digest mismatch")


@dataclass(frozen=True)
class BootHandoff:
    memory_map_key: int
    descriptor_version: int
    descriptor_size: int
    memory_ranges: tuple[MemoryRange, ...]
    framebuffer_base: int | None = None
    framebuffer_bytes: int = 0
    acpi_rsdp: int | None = None

    def validate(self, kernel: KernelImage) -> None:
        kernel.validate()
        if self.memory_map_key <= 0 or self.descriptor_version <= 0 or self.descriptor_size < 40:
            raise BootContractError("UEFI memory map metadata invalid")
        if not self.memory_ranges or len(self.memory_ranges) > MAX_MEMORY_RANGES:
            raise BootContractError("memory map range count invalid")
        ordered = sorted(self.memory_ranges, key=lambda item: item.base)
        previous_end = 0
        kernel_end = kernel.physical_base + kernel.byte_length
        kernel_covered = False
        for region in ordered:
            if region.base < 0 or region.length <= 0 or region.end - 1 > MAX_PHYSICAL_ADDRESS:
                raise BootContractError("memory range bounds invalid")
            if region.base < previous_end:
                raise BootContractError("memory ranges overlap")
            previous_end = region.end
            if region.base <= kernel.physical_base and kernel_end <= region.end:
                if region.kind is MemoryKind.LOADER:
                    kernel_covered = True
        if not kernel_covered:
            raise BootContractError("kernel image is not covered by loader-owned memory")
        if self.framebuffer_base is None and self.framebuffer_bytes != 0:
            raise BootContractError("framebuffer size without base")
        if self.framebuffer_base is not None:
            if self.framebuffer_base <= 0 or self.framebuffer_bytes <= 0:
                raise BootContractError("framebuffer bounds invalid")
            if self.framebuffer_base + self.framebuffer_bytes - 1 > MAX_PHYSICAL_ADDRESS:
                raise BootContractError("framebuffer exceeds physical address width")
        if self.acpi_rsdp is not None and not 0 < self.acpi_rsdp <= MAX_PHYSICAL_ADDRESS:
            raise BootContractError("ACPI RSDP pointer invalid")
