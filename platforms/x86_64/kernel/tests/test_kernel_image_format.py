import pathlib
import struct
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
from image_format import KernelImageError, parse_kernel_image

EH = struct.Struct("<16sHHIQQQIHHHHHH")
PH = struct.Struct("<IIQQQQQQ")


def fixture(*, flags=(5, 6), entry=0x100000, bad_file_range=False,
            overlap=False, dynamic=False):
    ident = b"\x7fELF" + bytes((2, 1, 1, 0)) + bytes(8)
    phoff = EH.size
    phnum = 2
    headers = EH.pack(ident, 2, 0x3E, 1, entry, phoff, 0, 0,
                      EH.size, PH.size, phnum, 0, 0, 0)
    offset = EH.size + phnum * PH.size
    p1 = PH.pack(2 if dynamic else 1, flags[0], offset if not bad_file_range else 0x10000,
                 0x100000, 0x100000, 16, 32, 1)
    p2addr = 0x100000 if overlap else 0x102000
    p2 = PH.pack(1, flags[1], offset + 16, p2addr, p2addr, 8, 16, 1)
    return headers + p1 + p2 + bytes(24)


class KernelImageFormatTests(unittest.TestCase):
    def test_accepts_static_wx_separated_image(self):
        image = parse_kernel_image(fixture())
        self.assertEqual(image.entry, 0x100000)
        self.assertEqual(len(image.segments), 2)

    def test_rejects_writable_executable_segment(self):
        with self.assertRaises(KernelImageError):
            parse_kernel_image(fixture(flags=(7, 6)))

    def test_rejects_out_of_bounds_file_range(self):
        with self.assertRaises(KernelImageError):
            parse_kernel_image(fixture(bad_file_range=True))

    def test_rejects_overlapping_load_ranges(self):
        with self.assertRaises(KernelImageError):
            parse_kernel_image(fixture(overlap=True))

    def test_rejects_dynamic_images(self):
        with self.assertRaises(KernelImageError):
            parse_kernel_image(fixture(dynamic=True))

    def test_rejects_relocation_section(self):
        blob = bytearray(fixture())
        shoff = len(blob)
        struct.pack_into('<Q', blob, 40, shoff)
        struct.pack_into('<H', blob, 58, 64)
        struct.pack_into('<H', blob, 60, 1)
        blob.extend(struct.pack('<IIQQQQIIQQ', 0, 4, 0, 0, 0, 0, 0, 0, 0, 0))
        with self.assertRaises(KernelImageError):
            parse_kernel_image(blob)

    def test_rejects_non_identity_load_address(self):
        blob = bytearray(fixture())
        struct.pack_into('<Q', blob, EH.size + 16, 0x200000)
        with self.assertRaises(KernelImageError):
            parse_kernel_image(blob)

    def test_rejects_entry_outside_executable_segment(self):
        with self.assertRaises(KernelImageError):
            parse_kernel_image(fixture(entry=0x102000))

    def test_rejects_truncated_header(self):
        with self.assertRaises(KernelImageError):
            parse_kernel_image(b"\x7fELF")


if __name__ == "__main__":
    unittest.main()
