import hashlib
import pathlib
import struct
import subprocess
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]

def fat12_entry(fat, cluster):
    off = cluster + cluster // 2
    value = struct.unpack_from("<H", fat, off)[0]
    return (value >> 4) & 0xFFF if cluster & 1 else value & 0xFFF

def read_fat_file(image, cluster, size):
    fat = image[512:512 + 9 * 512]
    data_start = 33 * 512
    out = bytearray()
    seen = set()
    while cluster >= 2 and cluster < 0xFF8 and len(out) < size:
        if cluster in seen: raise AssertionError("FAT cluster cycle")
        seen.add(cluster)
        off = data_start + (cluster - 2) * 512
        out.extend(image[off:off + 512])
        cluster = fat12_entry(fat, cluster)
    if len(out) < size: raise AssertionError("FAT chain shorter than declared file")
    return bytes(out[:size])

class UefiImageTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        subprocess.run(["make", "qemu-image"], cwd=ROOT, check=True)
        cls.efi = (ROOT / "build/BOOTX64-DEV.EFI").read_bytes()
        cls.kernel = (ROOT.parent / "kernel/build/orbi-kernel.elf").read_bytes()
        cls.img = (ROOT / "build/orbi-uefi-x86_64.img").read_bytes()

    def test_efi_is_pe32_plus_x64_application(self):
        self.assertEqual(self.efi[:2], b"MZ")
        off = struct.unpack_from("<I", self.efi, 0x3C)[0]
        self.assertEqual(self.efi[off:off + 4], b"PE\0\0")
        self.assertEqual(struct.unpack_from("<H", self.efi, off + 4)[0], 0x8664)
        self.assertEqual(struct.unpack_from("<H", self.efi, off + 24)[0], 0x20B)
        self.assertEqual(struct.unpack_from("<H", self.efi, off + 24 + 68)[0], 10)

    def test_image_is_fat12_removable_media(self):
        self.assertEqual(len(self.img), 1474560)
        self.assertEqual(self.img[510:512], b"\x55\xaa")
        self.assertEqual(self.img[54:62], b"FAT12   ")
        self.assertEqual(struct.unpack_from("<H", self.img, 11)[0], 512)

    def test_root_contains_kernel_and_boot_path(self):
        root = 19 * 512
        self.assertEqual(self.img[root:root + 11], b"EFI        ")
        self.assertEqual(self.img[root + 32:root + 43], b"KERNEL  ELF")
        kernel_cluster = struct.unpack_from("<H", self.img, root + 32 + 26)[0]
        kernel_size = struct.unpack_from("<I", self.img, root + 32 + 28)[0]
        self.assertEqual(kernel_size, len(self.kernel))
        self.assertEqual(read_fat_file(self.img, kernel_cluster, kernel_size), self.kernel)

    def test_manifest_is_exact_and_binds_kernel_bytes_and_entry(self):
        root = 19 * 512
        self.assertEqual(self.img[root + 64:root + 75], b"KERNEL  MAN")
        cluster = struct.unpack_from("<H", self.img, root + 64 + 26)[0]
        size = struct.unpack_from("<I", self.img, root + 64 + 28)[0]
        manifest = read_fat_file(self.img, cluster, size)
        self.assertEqual(size, 168)
        self.assertEqual(manifest[:8], b"ORBIKMF1")
        self.assertEqual(struct.unpack_from("<HHI", manifest, 8), (1, 168, 0x8664))
        self.assertEqual(struct.unpack_from("<Q", manifest, 16)[0], len(self.kernel))
        self.assertEqual(manifest[72:104], hashlib.sha256(self.kernel).digest())
        self.assertEqual(len(manifest[104:168]), 64)
        self.assertNotEqual(manifest[104:168], bytes(64))
        self.assertNotEqual(manifest[104:168], bytes([0xA5]) * 64)

    def test_boot_efi_payload_matches_compiled_application(self):
        data = 33 * 512
        boot = data + 512
        self.assertEqual(self.img[data + 64:data + 75], b"BOOT       ")
        self.assertEqual(self.img[boot + 64:boot + 75], b"BOOTX64 EFI")
        cluster = struct.unpack_from("<H", self.img, boot + 64 + 26)[0]
        size = struct.unpack_from("<I", self.img, boot + 64 + 28)[0]
        self.assertEqual(size, len(self.efi))
        self.assertEqual(read_fat_file(self.img, cluster, size), self.efi)

if __name__ == "__main__":
    unittest.main()
