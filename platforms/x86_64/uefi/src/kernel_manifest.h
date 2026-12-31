#ifndef ORBI_KERNEL_MANIFEST_H
#define ORBI_KERNEL_MANIFEST_H
#include <stdint.h>
#include <stddef.h>

#define ORBI_KERNEL_MANIFEST_BYTES 168U
#define ORBI_KERNEL_MANIFEST_MESSAGE_BYTES 110U
#define ORBI_KERNEL_MANIFEST_VERSION 1U
#define ORBI_KERNEL_ARCH_X86_64 0x8664U
#define ORBI_KERNEL_ARCH_AARCH64 0xaa64U
#define ORBI_KERNEL_MAX_IMAGE_BYTES (512ULL * 1024ULL * 1024ULL)

/* Parsed values are copied into aligned storage; the on-disk format is little-endian. */
typedef struct {
    uint16_t version;
    uint32_t architecture;
    uint64_t image_size;
    uint64_t entry_offset;
    uint64_t rollback_index;
    uint8_t key_id[32];
    uint8_t image_sha256[32];
    uint8_t signature[64];
} ORBI_KERNEL_MANIFEST;

/* parse() is the x86_64 compatibility entry point. Architecture-neutral
 * consumers must use parse_arch() with their exact expected PE machine value.
 */
int orbi_kernel_manifest_parse(const uint8_t *bytes, size_t length,
                               ORBI_KERNEL_MANIFEST *out);
int orbi_kernel_manifest_parse_arch(const uint8_t *bytes, size_t length,
                                    uint32_t expected_architecture,
                                    ORBI_KERNEL_MANIFEST *out);
int orbi_kernel_manifest_canonical_message(const ORBI_KERNEL_MANIFEST *manifest,
                                            uint8_t out[ORBI_KERNEL_MANIFEST_MESSAGE_BYTES]);
#endif
