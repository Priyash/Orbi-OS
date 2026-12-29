import hashlib
import unittest

from boot_contract import BootContractError, BootHandoff, KernelImage, MemoryKind, MemoryRange


class KernelBootContractTests(unittest.TestCase):
    def setUp(self):
        self.payload = b"orbi-kernel-test-image"
        self.kernel = KernelImage(0x200000, len(self.payload), 0, hashlib.sha256(self.payload).hexdigest())
        self.handoff = BootHandoff(
            memory_map_key=7, descriptor_version=1, descriptor_size=48,
            memory_ranges=(MemoryRange(0x100000, 0x400000, MemoryKind.LOADER),),
            framebuffer_base=0x800000, framebuffer_bytes=0x100000, acpi_rsdp=0x90000,
        )

    def test_valid_handoff(self):
        self.kernel.verify_bytes(self.payload)
        self.handoff.validate(self.kernel)

    def test_rejects_digest_mismatch(self):
        with self.assertRaisesRegex(BootContractError, "digest mismatch"):
            self.kernel.verify_bytes(b"X" + self.payload[1:])

    def test_rejects_entry_outside_image(self):
        bad = KernelImage(0x200000, len(self.payload), len(self.payload), self.kernel.sha256)
        with self.assertRaisesRegex(BootContractError, "entry"):
            bad.validate()

    def test_rejects_overlapping_memory_ranges(self):
        bad = BootHandoff(7, 1, 48, (
            MemoryRange(0x100000, 0x300000, MemoryKind.USABLE),
            MemoryRange(0x200000, 0x1000, MemoryKind.RESERVED),
        ))
        with self.assertRaisesRegex(BootContractError, "overlap"):
            bad.validate(self.kernel)

    def test_rejects_kernel_in_unallocated_conventional_memory(self):
        bad = BootHandoff(7, 1, 48, (MemoryRange(0x100000, 0x400000, MemoryKind.USABLE),))
        with self.assertRaisesRegex(BootContractError, "loader-owned"):
            bad.validate(self.kernel)

    def test_rejects_kernel_in_reserved_memory(self):
        bad = BootHandoff(7, 1, 48, (MemoryRange(0x100000, 0x400000, MemoryKind.RESERVED),))
        with self.assertRaisesRegex(BootContractError, "loader-owned"):
            bad.validate(self.kernel)

    def test_rejects_memory_map_without_firmware_key(self):
        bad = BootHandoff(0, 1, 48, self.handoff.memory_ranges)
        with self.assertRaisesRegex(BootContractError, "metadata"):
            bad.validate(self.kernel)

    def test_rejects_too_many_memory_ranges(self):
        ranges = tuple(MemoryRange(0x100000 + i * 0x2000, 0x1000, MemoryKind.USABLE) for i in range(257))
        bad = BootHandoff(7, 1, 48, ranges)
        with self.assertRaisesRegex(BootContractError, "count"):
            bad.validate(self.kernel)

    def test_rejects_framebuffer_size_without_base(self):
        bad = BootHandoff(7, 1, 48, self.handoff.memory_ranges, framebuffer_bytes=4096)
        with self.assertRaisesRegex(BootContractError, "without base"):
            bad.validate(self.kernel)

    def test_rejects_wrong_architecture(self):
        bad = KernelImage(0x200000, len(self.payload), 0, self.kernel.sha256, "aarch64")
        with self.assertRaisesRegex(BootContractError, "architecture"):
            bad.validate()

    def test_rejects_overflowing_physical_range(self):
        bad = KernelImage((1 << 52) - 2, 8, 0, self.kernel.sha256)
        with self.assertRaisesRegex(BootContractError, "physical address"):
            bad.validate()


if __name__ == "__main__":
    unittest.main()
