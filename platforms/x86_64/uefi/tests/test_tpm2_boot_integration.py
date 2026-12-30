import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
SOURCE = (ROOT / "src/uefi_kernel_loader.c").read_text()
TPM_SOURCE = (ROOT / "src/tpm2_nv_counter.c").read_text()
TPM_HEADER = (ROOT / "src/tpm2_nv_counter.h").read_text()
MAKEFILE = (ROOT / "Makefile").read_text()


class TpmBootIntegrationTests(unittest.TestCase):
    def test_production_boot_is_disabled_by_default(self):
        self.assertIn("#ifndef ORBI_PRODUCTION_BOOT_QUALIFIED\n#define ORBI_PRODUCTION_BOOT_QUALIFIED 0", SOURCE)
        self.assertIn("#ifndef ORBI_DEV_UNSIGNED_BOOT\n#define ORBI_DEV_UNSIGNED_BOOT 0", SOURCE)

    def test_tpm2_protocol_and_config_are_compile_gated(self):
        gate = SOURCE.index("#if ORBI_PRODUCTION_BOOT_QUALIFIED")
        protocol = SOURCE.index("tcg2_protocol_guid", gate)
        config = SOURCE.index("tpm_counter_config_name", gate)
        self.assertLess(gate, protocol)
        self.assertLess(protocol, config)
        self.assertIn("EFI_TCG2_PROTOCOL", SOURCE)
        self.assertIn("SubmitCommand", SOURCE)

    def test_authenticated_counter_config_is_exactly_validated_and_zeroized(self):
        loader = SOURCE.split("static int load_tpm_counter_config", 1)[1].split(
            "static int submit_tpm_command", 1
        )[0]
        self.assertIn("size!=ORBI_TPM_COUNTER_CONFIG_BYTES", loader)
        self.assertIn("orbi_tpm2_counter_config_attributes_valid(attributes)", loader)
        self.assertIn("orbi_tpm2_counter_config_parse", loader)
        self.assertIn("secure_zero(bytes,sizeof(bytes))", loader)

    def test_tcg2_adapter_bounds_command_and_response_lengths(self):
        adapter = SOURCE.split("static int submit_tpm_command", 1)[1].split(
            "static int advance_rollback_counter", 1
        )[0]
        self.assertIn("command_bytes>UINT32_MAX", adapter)
        self.assertIn("response_capacity>UINT32_MAX", adapter)
        self.assertIn("actual<10||actual>response_capacity", adapter)
        self.assertIn("*response_bytes=actual", adapter)

    def test_counter_target_uses_device_baseline_and_signed_release_epoch(self):
        advance = SOURCE.split("static int advance_rollback_counter", 1)[1].split(
            "#endif", 1
        )[0]
        self.assertIn("orbi_tpm2_counter_target(baseline,release_index,&target)", advance)
        self.assertIn("orbi_tpm2_nv_counter_advance", advance)
        self.assertIn("verified==target", advance)
        self.assertIn("secure_zero(auth,sizeof(auth))", advance)

    def test_verified_manifest_precedes_counter_and_counter_precedes_segment_allocation(self):
        entry = SOURCE.split("EFI_STATUS efi_main", 1)[1]
        manifest = entry.index("validate_manifest(")
        counter = entry.index("advance_rollback_counter(")
        allocation = entry.index("load_segments(")
        self.assertLess(manifest, counter)
        self.assertLess(counter, allocation)

    def test_production_failure_never_falls_through_to_kernel_load(self):
        entry = SOURCE.split("EFI_STATUS efi_main", 1)[1]
        gate = entry.index("#if ORBI_PRODUCTION_BOOT_QUALIFIED")
        failure = entry.index("return EFI_SECURITY_VIOLATION", gate)
        allocation = entry.index("load_segments(", gate)
        self.assertLess(failure, allocation)
        self.assertIn("#else", entry[gate:allocation])

    def test_counter_codec_rejects_unexpected_nv_attributes_and_bounds_retries(self):
        self.assertIn("(attributes & ~allowed) != 0", TPM_SOURCE)
        self.assertIn("attempt < 3", TPM_SOURCE)
        self.assertIn("TPM_RC_RETRY", TPM_SOURCE)
        self.assertIn("nv_index != ORBI_TPM2_NV_INDEX", TPM_SOURCE)
        self.assertIn("requested_epoch != current + 1U", TPM_SOURCE)

    def test_tpm_host_fault_injection_is_part_of_build(self):
        self.assertIn("tests/test_tpm2_nv_counter.c", MAKEFILE)
        self.assertIn("src/tpm2_nv_counter.c", MAKEFILE)
        self.assertIn("ORBI_TPM2_NV_INDEX 0x0180B100U", TPM_HEADER)


if __name__ == "__main__":
    unittest.main()
