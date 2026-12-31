#ifndef ORBI_COMMON_KERNEL_PHYSICAL_PAGES_H
#define ORBI_COMMON_KERNEL_PHYSICAL_PAGES_H

#include <stddef.h>
#include <stdint.h>

#define ORBI_PHYS_PAGE_BYTES 4096ULL
#define ORBI_PHYS_MAX_EXTENTS 512U
#define ORBI_PHYS_MAX_ALLOCS 1024U
#define ORBI_PHYS_MAX_RESERVED 128U

typedef struct {
    uint64_t base;
    uint64_t bytes;
} orbi_phys_range;

typedef struct {
    uint64_t base;
    uint64_t pages;
} orbi_phys_extent;

typedef struct {
    orbi_phys_extent free_extents[ORBI_PHYS_MAX_EXTENTS];
    orbi_phys_extent allocations[ORBI_PHYS_MAX_ALLOCS];
    size_t free_count;
    size_t allocation_count;
    uint64_t physical_limit;
} orbi_phys_allocator;

/* Usable ranges are rounded inward; reserved ranges are rounded outward.
 * All mutation must be externally serialized by a kernel lock. */
int orbi_phys_allocator_init(orbi_phys_allocator *allocator,
                             const orbi_phys_range *usable, size_t usable_count,
                             const orbi_phys_range *reserved, size_t reserved_count,
                             uint64_t physical_limit);
int orbi_phys_alloc_pages(orbi_phys_allocator *allocator, uint64_t pages,
                          uint64_t alignment_pages, uint64_t max_address,
                          uint64_t *physical_base);
int orbi_phys_free_pages(orbi_phys_allocator *allocator, uint64_t physical_base,
                         uint64_t pages);
uint64_t orbi_phys_available_pages(const orbi_phys_allocator *allocator);

#endif
