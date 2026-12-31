#ifndef ORBI_AARCH64_PHYSICAL_ALLOCATOR_H
#define ORBI_AARCH64_PHYSICAL_ALLOCATOR_H
#include <stddef.h>
#include <stdint.h>
#include "memory_map.h"

#define ORBI_AARCH64_PHYS_ALLOCATOR_MAX_EXTENTS 4096U
#define ORBI_AARCH64_PHYS_ALLOCATOR_MAX_ALLOCS 4096U
#define ORBI_AARCH64_PHYS_ALLOCATOR_MAX_RESERVED 128U
#define ORBI_AARCH64_PHYS_PAGE_BYTES 4096U

typedef struct {
    uint64_t base;
    uint64_t pages;
} orbi_aarch64_phys_extent;

typedef struct {
    uint64_t base;
    uint64_t size;
} orbi_aarch64_phys_reserved;

typedef struct {
    orbi_aarch64_phys_extent free_extents[ORBI_AARCH64_PHYS_ALLOCATOR_MAX_EXTENTS];
    orbi_aarch64_phys_extent allocations[ORBI_AARCH64_PHYS_ALLOCATOR_MAX_ALLOCS];
    size_t free_count;
    size_t allocation_count;
} orbi_aarch64_physical_allocator;

/* Build a first-fit allocator from UEFI EfiConventionalMemory descriptors.
 * Reserved ranges are rounded outward to pages and excluded before use.
 * Loader, runtime, MMIO, unaccepted and unusable memory are never allocated.
 */
int orbi_aarch64_physical_allocator_init(
    orbi_aarch64_physical_allocator *allocator,
    const void *memory_map, size_t map_bytes, size_t descriptor_bytes,
    uint32_t descriptor_version,
    const orbi_aarch64_phys_reserved *reserved, size_t reserved_count);

/* alignment_pages must be a power of two. max_address is an exclusive
 * physical ceiling; zero means the full supported 48-bit range.
 */
int orbi_aarch64_physical_alloc_pages(orbi_aarch64_physical_allocator *allocator,
                                      uint64_t pages, uint64_t alignment_pages,
                                      uint64_t max_address, uint64_t *physical_base);

/* Only an exact outstanding allocation can be freed. Partial frees, overlap,
 * double-free and unaligned ranges are rejected.
 */
int orbi_aarch64_physical_free_pages(orbi_aarch64_physical_allocator *allocator,
                                     uint64_t physical_base, uint64_t pages);
uint64_t orbi_aarch64_physical_available_pages(
    const orbi_aarch64_physical_allocator *allocator);

#endif
