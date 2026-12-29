import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
SOURCE = (ROOT / "src/orbi_boot.c").read_text()


class UefiHandoffSourceTests(unittest.TestCase):
    def test_memory_map_capture_is_bounded_and_allocates_before_snapshot(self):
        capture = SOURCE.split("EFI_STATUS orbi_capture_memory_map", 1)[1].split(
            "/* UEFI requires a fresh memory-map key", 1
        )[0]
        self.assertIn("EFI_MAX_MEMORY_MAP_BYTES", capture)
        self.assertLess(capture.index("status = bs->AllocatePool"), capture.index("status = bs->GetMemoryMap"))
        self.assertIn("map->BufferCapacity", capture)
        self.assertIn("descriptor_size < sizeof(EFI_MEMORY_DESCRIPTOR)", capture)

    def test_exit_boot_services_retries_only_stale_map_key(self):
        retry = SOURCE.split("EFI_STATUS orbi_exit_boot_services_retry", 1)[1].split(
            "EFI_STATUS efi_main", 1
        )[0]
        self.assertIn("attempt < 4", retry)
        self.assertIn("status != EFI_INVALID_PARAMETER", retry)
        self.assertIn("bs->GetMemoryMap", retry)
        self.assertIn("map->BufferCapacity", retry)

    def test_boot_services_are_not_exited_without_kernel(self):
        entry = SOURCE.split("EFI_STATUS efi_main", 1)[1]
        self.assertNotIn("orbi_exit_boot_services_retry(", entry)
        self.assertIn("Kernel handoff is fail-closed", SOURCE)

    def test_memory_map_snapshot_carries_firmware_key_and_descriptor_metadata(self):
        self.assertIn("map->MapKey = key", SOURCE)
        self.assertIn("map->DescriptorSize = descriptor_size", SOURCE)
        self.assertIn("map->DescriptorVersion = descriptor_version", SOURCE)



    def test_c_handoff_layout_matches_rust_abi(self):
        self.assertIn("sizeof(ORBI_KERNEL_HANDOFF) == 120", SOURCE)
        self.assertIn("KernelBase) == 32", SOURCE)
        self.assertIn("ORBI_HANDOFF_VERSION 1U", SOURCE)

    def test_native_handoff_rejects_bad_ranges_and_untrusted_memory(self):
        validator = SOURCE.split("int orbi_validate_kernel_handoff", 1)[1].split(
            "/* UEFI requires a fresh memory-map key", 1
        )[0]
        self.assertIn("ORBI_MAX_MEMORY_REGIONS", validator)
        self.assertIn("kernel_loader_owned", validator)
        self.assertIn("framebuffer_reserved", validator)
        self.assertIn("NumberOfPages", validator)
        self.assertIn("ORBI_MAX_PHYSICAL_ADDRESS", validator)
        self.assertIn("EfiLoaderCode/Data -> loader-owned", SOURCE)
        self.assertIn("kind == 7", validator)

if __name__ == "__main__":
    unittest.main()
