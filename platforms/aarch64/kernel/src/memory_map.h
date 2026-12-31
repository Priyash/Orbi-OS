#ifndef ORBI_AARCH64_MEMORY_MAP_H
#define ORBI_AARCH64_MEMORY_MAP_H
#include <stddef.h>
#include <stdint.h>

#define ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_BYTES 40U
#define ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_MAX_BYTES 256U
#define ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_MAX_COUNT 4096U
#define ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_VERSION 1U
#define ORBI_AARCH64_EFI_LOADER_CODE 1U
#define ORBI_AARCH64_EFI_LOADER_DATA 2U
#define ORBI_AARCH64_EFI_CONVENTIONAL_MEMORY 7U

/* Validates a captured UEFI memory map and proves that the kernel, stack and
 * optional DTB are owned by the expected loader allocation types. The map
 * must be the exact byte range returned by GetMemoryMap before ExitBootServices.
 */
int orbi_aarch64_memory_map_capacity(size_t required_bytes, size_t descriptor_bytes,
                                      size_t slack_descriptors, size_t *capacity_bytes);

int orbi_aarch64_validate_memory_map_structure(const void *map, size_t map_bytes,
                                              size_t descriptor_bytes, uint32_t descriptor_version);

int orbi_aarch64_validate_memory_map(const void *map, size_t map_bytes,
                                     size_t descriptor_bytes, uint32_t descriptor_version,
                                     uint64_t kernel_base, uint64_t kernel_size,
                                     uint64_t stack_base, uint64_t stack_size,
                                     uint64_t dtb_base, uint64_t dtb_size);
#endif
