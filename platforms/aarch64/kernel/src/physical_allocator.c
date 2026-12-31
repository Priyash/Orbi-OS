#include "physical_allocator.h"

#define MAX_PHYS (1ULL << 48)
#define PAGE_BYTES ORBI_AARCH64_PHYS_PAGE_BYTES
#define MAX_EXTENTS ORBI_AARCH64_PHYS_ALLOCATOR_MAX_EXTENTS
#define MAX_ALLOCS ORBI_AARCH64_PHYS_ALLOCATOR_MAX_ALLOCS
#define MAX_RESERVED ORBI_AARCH64_PHYS_ALLOCATOR_MAX_RESERVED

static uint32_t read_le32(const uint8_t *p) {
    return (uint32_t)p[0] | ((uint32_t)p[1] << 8) |
           ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
}
static uint64_t read_le64(const uint8_t *p) {
    uint64_t value = 0;
    for (size_t i = 0; i < 8; ++i) value |= (uint64_t)p[i] << (i * 8U);
    return value;
}
static int checked_range(uint64_t base, uint64_t size, uint64_t *end) {
    if (size == 0 || base >= MAX_PHYS || size > MAX_PHYS - base) return 0;
    *end = base + size;
    return 1;
}
static void remove_extent(orbi_aarch64_physical_allocator *a, size_t index) {
    for (size_t i = index + 1; i < a->free_count; ++i)
        a->free_extents[i - 1] = a->free_extents[i];
    --a->free_count;
}
static int insert_extent(orbi_aarch64_physical_allocator *a, size_t index,
                         uint64_t base, uint64_t pages) {
    if (a->free_count >= MAX_EXTENTS || index > a->free_count || pages == 0) return 0;
    for (size_t i = a->free_count; i > index; --i)
        a->free_extents[i] = a->free_extents[i - 1];
    a->free_extents[index].base = base;
    a->free_extents[index].pages = pages;
    ++a->free_count;
    return 1;
}
static void sort_extents(orbi_aarch64_physical_allocator *a) {
    for (size_t i = 1; i < a->free_count; ++i) {
        orbi_aarch64_phys_extent value = a->free_extents[i];
        size_t j = i;
        while (j > 0 && a->free_extents[j - 1].base > value.base) {
            a->free_extents[j] = a->free_extents[j - 1];
            --j;
        }
        a->free_extents[j] = value;
    }
}
static int subtract_reserved(orbi_aarch64_physical_allocator *a,
                             uint64_t reserve_base, uint64_t reserve_end) {
    size_t i = 0;
    while (i < a->free_count) {
        uint64_t base = a->free_extents[i].base;
        uint64_t end = base + a->free_extents[i].pages * PAGE_BYTES;
        if (reserve_base >= end || reserve_end <= base) { ++i; continue; }
        if (reserve_base <= base && reserve_end >= end) {
            remove_extent(a, i);
            continue;
        }
        if (reserve_base <= base) {
            a->free_extents[i].base = reserve_end;
            a->free_extents[i].pages = (end - reserve_end) / PAGE_BYTES;
            ++i;
            continue;
        }
        if (reserve_end >= end) {
            a->free_extents[i].pages = (reserve_base - base) / PAGE_BYTES;
            ++i;
            continue;
        }
        if (!insert_extent(a, i + 1, reserve_end,
                           (end - reserve_end) / PAGE_BYTES)) return 0;
        a->free_extents[i].pages = (reserve_base - base) / PAGE_BYTES;
        i += 2;
    }
    return 1;
}

int orbi_aarch64_physical_allocator_init(
    orbi_aarch64_physical_allocator *allocator,
    const void *memory_map, size_t map_bytes, size_t descriptor_bytes,
    uint32_t descriptor_version,
    const orbi_aarch64_phys_reserved *reserved, size_t reserved_count) {
    const uint8_t *map = (const uint8_t *)memory_map;
    size_t descriptor_count;
    uint64_t reserved_base[MAX_RESERVED], reserved_end[MAX_RESERVED];

    if (!allocator) return 0;
    allocator->free_count = 0;
    allocator->allocation_count = 0;
    if (!map || reserved_count > MAX_RESERVED ||
        (reserved_count != 0 && !reserved) ||
        !orbi_aarch64_validate_memory_map_structure(map, map_bytes,
                                                    descriptor_bytes,
                                                    descriptor_version)) goto fail;
    descriptor_count = map_bytes / descriptor_bytes;

    for (size_t i = 0; i < reserved_count; ++i) {
        uint64_t end, rounded_end;
        if (!checked_range(reserved[i].base, reserved[i].size, &end)) goto fail;
        reserved_base[i] = reserved[i].base & ~(PAGE_BYTES - 1U);
        if (end > MAX_PHYS - (PAGE_BYTES - 1U)) rounded_end = MAX_PHYS;
        else rounded_end = (end + PAGE_BYTES - 1U) & ~(PAGE_BYTES - 1U);
        reserved_end[i] = rounded_end;
        if (reserved_end[i] <= reserved_base[i]) goto fail;
        for (size_t j = 0; j < i; ++j) {
            if (reserved_base[i] < reserved_end[j] &&
                reserved_base[j] < reserved_end[i]) goto fail;
        }
    }

    for (size_t i = 0; i < descriptor_count; ++i) {
        const uint8_t *d = map + i * descriptor_bytes;
        uint64_t base, pages, bytes, end;
        if (read_le32(d) != ORBI_AARCH64_EFI_CONVENTIONAL_MEMORY) continue;
        base = read_le64(d + 8);
        pages = read_le64(d + 24);
        if (pages == 0 || pages > UINT64_MAX / PAGE_BYTES) goto fail;
        bytes = pages * PAGE_BYTES;
        if (!checked_range(base, bytes, &end) ||
            (base & (PAGE_BYTES - 1U)) != 0 ||
            allocator->free_count >= MAX_EXTENTS) goto fail;
        allocator->free_extents[allocator->free_count].base = base;
        allocator->free_extents[allocator->free_count].pages = pages;
        ++allocator->free_count;
    }
    sort_extents(allocator);
    for (size_t i = 0; i < reserved_count; ++i) {
        if (!subtract_reserved(allocator, reserved_base[i], reserved_end[i])) goto fail;
    }
    if (allocator->free_count == 0) goto fail;
    return 1;

fail:
    allocator->free_count = 0;
    allocator->allocation_count = 0;
    return 0;
}

int orbi_aarch64_physical_alloc_pages(orbi_aarch64_physical_allocator *allocator,
                                      uint64_t pages, uint64_t alignment_pages,
                                      uint64_t max_address, uint64_t *physical_base) {
    uint64_t bytes, alignment;
    if (!physical_base) return 0;
    *physical_base = 0;
    if (!allocator || pages == 0 || alignment_pages == 0 ||
        (alignment_pages & (alignment_pages - 1U)) != 0 ||
        pages > UINT64_MAX / PAGE_BYTES ||
        alignment_pages > UINT64_MAX / PAGE_BYTES ||
        allocator->free_count > MAX_EXTENTS ||
        allocator->allocation_count >= MAX_ALLOCS ||
        (max_address != 0 && (max_address > MAX_PHYS || max_address < PAGE_BYTES)))
        return 0;
    bytes = pages * PAGE_BYTES;
    alignment = alignment_pages * PAGE_BYTES;

    for (size_t i = 0; i < allocator->free_count; ++i) {
        uint64_t extent_base = allocator->free_extents[i].base;
        uint64_t extent_bytes = allocator->free_extents[i].pages * PAGE_BYTES;
        uint64_t extent_end = extent_base + extent_bytes;
        uint64_t aligned_base, allocation_end;
        if (extent_base > UINT64_MAX - (alignment - 1U)) continue;
        aligned_base = (extent_base + alignment - 1U) & ~(alignment - 1U);
        if (aligned_base > extent_end || bytes > extent_end - aligned_base) continue;
        allocation_end = aligned_base + bytes;
        if (max_address != 0 && allocation_end > max_address) continue;

        if (aligned_base != extent_base && allocation_end != extent_end &&
            allocator->free_count >= MAX_EXTENTS) continue;
        allocator->allocations[allocator->allocation_count].base = aligned_base;
        allocator->allocations[allocator->allocation_count].pages = pages;
        ++allocator->allocation_count;

        if (aligned_base == extent_base && allocation_end == extent_end) {
            remove_extent(allocator, i);
        } else if (aligned_base == extent_base) {
            allocator->free_extents[i].base = allocation_end;
            allocator->free_extents[i].pages = (extent_end - allocation_end) / PAGE_BYTES;
        } else if (allocation_end == extent_end) {
            allocator->free_extents[i].pages = (aligned_base - extent_base) / PAGE_BYTES;
        } else {
            if (!insert_extent(allocator, i + 1, allocation_end,
                               (extent_end - allocation_end) / PAGE_BYTES)) {
                --allocator->allocation_count;
                return 0;
            }
            allocator->free_extents[i].pages = (aligned_base - extent_base) / PAGE_BYTES;
        }
        *physical_base = aligned_base;
        return 1;
    }
    return 0;
}

int orbi_aarch64_physical_free_pages(orbi_aarch64_physical_allocator *allocator,
                                     uint64_t physical_base, uint64_t pages) {
    uint64_t bytes, end;
    size_t allocation_index = MAX_ALLOCS, insert_at = 0;
    if (!allocator || pages == 0 || pages > UINT64_MAX / PAGE_BYTES ||
        (physical_base & (PAGE_BYTES - 1U)) != 0 ||
        allocator->free_count > MAX_EXTENTS ||
        allocator->allocation_count > MAX_ALLOCS) return 0;
    bytes = pages * PAGE_BYTES;
    if (!checked_range(physical_base, bytes, &end)) return 0;

    for (size_t i = 0; i < allocator->allocation_count; ++i) {
        if (allocator->allocations[i].base == physical_base &&
            allocator->allocations[i].pages == pages) {
            allocation_index = i;
            break;
        }
    }
    if (allocation_index == MAX_ALLOCS) return 0;

    while (insert_at < allocator->free_count &&
           allocator->free_extents[insert_at].base < physical_base) ++insert_at;
    if (insert_at > 0) {
        uint64_t previous_end = allocator->free_extents[insert_at - 1].base +
            allocator->free_extents[insert_at - 1].pages * PAGE_BYTES;
        if (previous_end > physical_base) return 0;
    }
    if (insert_at < allocator->free_count &&
        allocator->free_extents[insert_at].base < end) return 0;

    if (insert_at > 0) {
        orbi_aarch64_phys_extent *previous = &allocator->free_extents[insert_at - 1];
        uint64_t previous_end = previous->base + previous->pages * PAGE_BYTES;
        if (previous_end == physical_base) {
            previous->pages += pages;
            if (insert_at < allocator->free_count && end == allocator->free_extents[insert_at].base) {
                previous->pages += allocator->free_extents[insert_at].pages;
                remove_extent(allocator, insert_at);
            }
            goto remove_allocation;
        }
    }
    if (insert_at < allocator->free_count &&
        end == allocator->free_extents[insert_at].base) {
        allocator->free_extents[insert_at].base = physical_base;
        allocator->free_extents[insert_at].pages += pages;
        goto remove_allocation;
    }
    if (!insert_extent(allocator, insert_at, physical_base, pages)) return 0;

remove_allocation:
    for (size_t i = allocation_index + 1; i < allocator->allocation_count; ++i)
        allocator->allocations[i - 1] = allocator->allocations[i];
    --allocator->allocation_count;
    return 1;
}

uint64_t orbi_aarch64_physical_available_pages(
    const orbi_aarch64_physical_allocator *allocator) {
    uint64_t total = 0;
    if (!allocator || allocator->free_count > MAX_EXTENTS) return 0;
    for (size_t i = 0; i < allocator->free_count; ++i) {
        if (allocator->free_extents[i].pages > UINT64_MAX - total) return 0;
        total += allocator->free_extents[i].pages;
    }
    return total;
}
