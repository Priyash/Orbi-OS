#ifndef ORBI_AARCH64_KERNEL_IMAGE_H
#define ORBI_AARCH64_KERNEL_IMAGE_H

#include <stdint.h>

#define ORBI_AARCH64_ELF_MAX_SEGMENTS 16U
#define ORBI_AARCH64_ELF_MAX_IMAGE_BYTES (512ULL * 1024ULL * 1024ULL)
#define ORBI_AARCH64_ELF_MAX_PHYS (1ULL << 48)

typedef struct {
    uint64_t entry;
    uint64_t minimum_address;
    uint64_t maximum_address;
    uint16_t segment_count;
} orbi_aarch64_elf64_info;

/* Validate a static little-endian AArch64 ELF64 executable before loading.
 * This validates structure and W^X layout; it does not authenticate the image
 * or allocate/copy PT_LOAD segments.
 */
int orbi_aarch64_elf64_validate(const void *image, uint64_t image_bytes,
                                orbi_aarch64_elf64_info *info);

#endif
