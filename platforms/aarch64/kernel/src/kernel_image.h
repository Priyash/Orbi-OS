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

typedef struct {
    void *context;
    /* allocate_at must atomically reserve the exact physical range. */
    int (*allocate_at)(void *context, uint64_t physical_base, uint64_t bytes);
    void (*release)(void *context, uint64_t physical_base, uint64_t bytes);
    void (*copy_to_physical)(void *context, uint64_t physical_destination,
                             const void *source, uint64_t bytes);
    void (*zero_physical)(void *context, uint64_t physical_destination,
                          uint64_t bytes);
} orbi_aarch64_elf64_load_ops;

/* Validate a static little-endian AArch64 ELF64 executable before loading.
 * This validates structure and W^X layout; it does not authenticate the image.
 */
int orbi_aarch64_elf64_validate(const void *image, uint64_t image_bytes,
                                orbi_aarch64_elf64_info *info);

/* Allocate each PT_LOAD range at its linked physical address, copy file bytes,
 * and zero the memory tail. On failure, all earlier allocations are released.
 * The caller retains allocations after success and must only call this after
 * authenticating the complete image with the platform trust policy.
 */
int orbi_aarch64_elf64_load(const void *image, uint64_t image_bytes,
                            const orbi_aarch64_elf64_info *info,
                            const orbi_aarch64_elf64_load_ops *ops);

#endif
