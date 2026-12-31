#include "physical_pages.h"

static int checked_end(uint64_t base, uint64_t bytes, uint64_t limit, uint64_t *end) {
    if (bytes == 0 || base >= limit || bytes > limit - base) return 0;
    *end = base + bytes;
    return 1;
}
static int power_of_two(uint64_t value) {
    return value != 0 && (value & (value - 1U)) == 0;
}
static void remove_extent(orbi_phys_allocator *a, size_t index) {
    for (size_t i = index + 1; i < a->free_count; ++i)
        a->free_extents[i - 1] = a->free_extents[i];
    --a->free_count;
}
static int insert_extent(orbi_phys_allocator *a, size_t index,
                         uint64_t base, uint64_t pages) {
    if (a->free_count >= ORBI_PHYS_MAX_EXTENTS || index > a->free_count || pages == 0)
        return 0;
    for (size_t i = a->free_count; i > index; --i)
        a->free_extents[i] = a->free_extents[i - 1];
    a->free_extents[index] = (orbi_phys_extent){base, pages};
    ++a->free_count;
    return 1;
}
static void sort_extents(orbi_phys_allocator *a) {
    for (size_t i = 1; i < a->free_count; ++i) {
        orbi_phys_extent value = a->free_extents[i];
        size_t j = i;
        while (j > 0 && a->free_extents[j - 1].base > value.base) {
            a->free_extents[j] = a->free_extents[j - 1];
            --j;
        }
        a->free_extents[j] = value;
    }
}
static int insert_allocation(orbi_phys_allocator *a, uint64_t base,
                             uint64_t pages, size_t *index_out) {
    uint64_t bytes, end;
    size_t index = 0;
    if (a->allocation_count >= ORBI_PHYS_MAX_ALLOCS || pages == 0 ||
        pages > UINT64_MAX / ORBI_PHYS_PAGE_BYTES)
        return 0;
    bytes = pages * ORBI_PHYS_PAGE_BYTES;
    if (base >= a->physical_limit || bytes > a->physical_limit - base)
        return 0;
    end = base + bytes;
    while (index < a->allocation_count &&
           a->allocations[index].base < base) ++index;
    if (index > 0) {
        uint64_t previous_end = a->allocations[index - 1].base +
            a->allocations[index - 1].pages * ORBI_PHYS_PAGE_BYTES;
        if (previous_end > base) return 0;
    }
    if (index < a->allocation_count && end > a->allocations[index].base)
        return 0;
    for (size_t i = a->allocation_count; i > index; --i)
        a->allocations[i] = a->allocations[i - 1];
    a->allocations[index] = (orbi_phys_extent){base, pages};
    ++a->allocation_count;
    if (index_out) *index_out = index;
    return 1;
}
static void remove_allocation(orbi_phys_allocator *a, size_t index) {
    for (size_t i = index + 1; i < a->allocation_count; ++i)
        a->allocations[i - 1] = a->allocations[i];
    --a->allocation_count;
}
static int allocator_valid(const orbi_phys_allocator *a) {
    if (!a || a->physical_limit < ORBI_PHYS_PAGE_BYTES ||
        a->physical_limit > (1ULL << 52) ||
        (a->physical_limit & (ORBI_PHYS_PAGE_BYTES - 1U)) != 0 ||
        a->free_count > ORBI_PHYS_MAX_EXTENTS ||
        a->allocation_count > ORBI_PHYS_MAX_ALLOCS) return 0;
    for (size_t i = 0; i < a->free_count; ++i) {
        uint64_t bytes, end;
        if (a->free_extents[i].pages == 0 ||
            a->free_extents[i].pages > UINT64_MAX / ORBI_PHYS_PAGE_BYTES ||
            (a->free_extents[i].base & (ORBI_PHYS_PAGE_BYTES - 1U)) != 0)
            return 0;
        bytes = a->free_extents[i].pages * ORBI_PHYS_PAGE_BYTES;
        if (!checked_end(a->free_extents[i].base, bytes, a->physical_limit, &end) ||
            (i != 0 && a->free_extents[i - 1].base +
             a->free_extents[i - 1].pages * ORBI_PHYS_PAGE_BYTES > a->free_extents[i].base))
            return 0;
    }
    for (size_t i = 0; i < a->allocation_count; ++i) {
        uint64_t bytes, end;
        if (a->allocations[i].pages == 0 ||
            a->allocations[i].pages > UINT64_MAX / ORBI_PHYS_PAGE_BYTES ||
            (a->allocations[i].base & (ORBI_PHYS_PAGE_BYTES - 1U)) != 0)
            return 0;
        bytes = a->allocations[i].pages * ORBI_PHYS_PAGE_BYTES;
        if (!checked_end(a->allocations[i].base, bytes, a->physical_limit, &end) ||
            (i != 0 && a->allocations[i - 1].base +
             a->allocations[i - 1].pages * ORBI_PHYS_PAGE_BYTES > a->allocations[i].base))
            return 0;
    }
    {
        size_t free_index = 0, allocation_index = 0;
        while (free_index < a->free_count && allocation_index < a->allocation_count) {
            uint64_t free_end = a->free_extents[free_index].base +
                a->free_extents[free_index].pages * ORBI_PHYS_PAGE_BYTES;
            uint64_t allocation_end = a->allocations[allocation_index].base +
                a->allocations[allocation_index].pages * ORBI_PHYS_PAGE_BYTES;
            if (free_end <= a->allocations[allocation_index].base) ++free_index;
            else if (allocation_end <= a->free_extents[free_index].base) ++allocation_index;
            else return 0;
        }
    }
    return 1;
}
static int subtract_reserved(orbi_phys_allocator *a, uint64_t reserve_base,
                             uint64_t reserve_end) {
    size_t i = 0;
    while (i < a->free_count) {
        uint64_t base = a->free_extents[i].base;
        uint64_t end = base + a->free_extents[i].pages * ORBI_PHYS_PAGE_BYTES;
        if (reserve_base >= end || reserve_end <= base) { ++i; continue; }
        if (reserve_base <= base && reserve_end >= end) {
            remove_extent(a, i);
        } else if (reserve_base <= base) {
            a->free_extents[i].base = reserve_end;
            a->free_extents[i].pages = (end - reserve_end) / ORBI_PHYS_PAGE_BYTES;
            ++i;
        } else if (reserve_end >= end) {
            a->free_extents[i].pages = (reserve_base - base) / ORBI_PHYS_PAGE_BYTES;
            ++i;
        } else {
            if (!insert_extent(a, i + 1, reserve_end,
                               (end - reserve_end) / ORBI_PHYS_PAGE_BYTES)) return 0;
            a->free_extents[i].pages = (reserve_base - base) / ORBI_PHYS_PAGE_BYTES;
            i += 2;
        }
    }
    return 1;
}
int orbi_phys_allocator_init(orbi_phys_allocator *a,
                             const orbi_phys_range *usable, size_t usable_count,
                             const orbi_phys_range *reserved, size_t reserved_count,
                             uint64_t physical_limit) {
    uint64_t reserved_base[ORBI_PHYS_MAX_RESERVED];
    uint64_t reserved_end[ORBI_PHYS_MAX_RESERVED];
    if (!a) return 0;
    a->free_count = 0;
    a->allocation_count = 0;
    a->physical_limit = 0;
    if (!usable || usable_count == 0 || usable_count > ORBI_PHYS_MAX_EXTENTS ||
        reserved_count > ORBI_PHYS_MAX_RESERVED || (reserved_count != 0 && !reserved) ||
        physical_limit < ORBI_PHYS_PAGE_BYTES || physical_limit > (1ULL << 52) ||
        (physical_limit & (ORBI_PHYS_PAGE_BYTES - 1U)) != 0) goto fail;
    a->physical_limit = physical_limit;
    for (size_t i = 0; i < usable_count; ++i) {
        uint64_t end, base_aligned, end_aligned;
        if (!checked_end(usable[i].base, usable[i].bytes, physical_limit, &end)) goto fail;
        if (usable[i].base > UINT64_MAX - (ORBI_PHYS_PAGE_BYTES - 1U)) goto fail;
        base_aligned = (usable[i].base + ORBI_PHYS_PAGE_BYTES - 1U) &
                       ~(ORBI_PHYS_PAGE_BYTES - 1U);
        end_aligned = end & ~(ORBI_PHYS_PAGE_BYTES - 1U);
        if (end_aligned <= base_aligned) continue;
        a->free_extents[a->free_count++] =
            (orbi_phys_extent){base_aligned, (end_aligned - base_aligned) /
                                             ORBI_PHYS_PAGE_BYTES};
    }
    if (a->free_count == 0) goto fail;
    sort_extents(a);
    for (size_t i = 1; i < a->free_count; ++i) {
        uint64_t previous_end = a->free_extents[i - 1].base +
                                a->free_extents[i - 1].pages * ORBI_PHYS_PAGE_BYTES;
        if (previous_end > a->free_extents[i].base) goto fail;
    }
    for (size_t i = 0; i < reserved_count; ++i) {
        uint64_t end, rounded_end;
        if (!checked_end(reserved[i].base, reserved[i].bytes, physical_limit, &end) ||
            end > UINT64_MAX - (ORBI_PHYS_PAGE_BYTES - 1U)) goto fail;
        reserved_base[i] = reserved[i].base & ~(ORBI_PHYS_PAGE_BYTES - 1U);
        rounded_end = (end + ORBI_PHYS_PAGE_BYTES - 1U) &
                      ~(ORBI_PHYS_PAGE_BYTES - 1U);
        if (rounded_end > physical_limit) rounded_end = physical_limit;
        reserved_end[i] = rounded_end;
        if (reserved_end[i] <= reserved_base[i]) goto fail;
        for (size_t j = 0; j < i; ++j)
            if (reserved_base[i] < reserved_end[j] &&
                reserved_base[j] < reserved_end[i]) goto fail;
    }
    for (size_t i = 0; i < reserved_count; ++i)
        if (!subtract_reserved(a, reserved_base[i], reserved_end[i])) goto fail;
    if (a->free_count == 0 || !allocator_valid(a)) goto fail;
    return 1;
fail:
    a->free_count = 0;
    a->allocation_count = 0;
    a->physical_limit = 0;
    return 0;
}
int orbi_phys_alloc_pages(orbi_phys_allocator *a, uint64_t pages,
                          uint64_t alignment_pages, uint64_t max_address,
                          uint64_t *physical_base) {
    uint64_t bytes, alignment, ceiling;
    if (!physical_base) return 0;
    *physical_base = 0;
    if (!allocator_valid(a) || pages == 0 || !power_of_two(alignment_pages) ||
        pages > UINT64_MAX / ORBI_PHYS_PAGE_BYTES ||
        alignment_pages > UINT64_MAX / ORBI_PHYS_PAGE_BYTES ||
        a->allocation_count >= ORBI_PHYS_MAX_ALLOCS) return 0;
    bytes = pages * ORBI_PHYS_PAGE_BYTES;
    alignment = alignment_pages * ORBI_PHYS_PAGE_BYTES;
    ceiling = max_address == 0 ? a->physical_limit : max_address;
    if (ceiling > a->physical_limit || ceiling < ORBI_PHYS_PAGE_BYTES) return 0;
    for (size_t i = 0; i < a->free_count; ++i) {
        uint64_t base = a->free_extents[i].base;
        uint64_t extent_end = base + a->free_extents[i].pages * ORBI_PHYS_PAGE_BYTES;
        uint64_t aligned, end;
        if (base > UINT64_MAX - (alignment - 1U)) continue;
        aligned = (base + alignment - 1U) & ~(alignment - 1U);
        if (aligned > extent_end || bytes > extent_end - aligned) continue;
        end = aligned + bytes;
        if (end > ceiling) continue;
        if (aligned != base && end != extent_end &&
            a->free_count >= ORBI_PHYS_MAX_EXTENTS) continue;
        size_t allocation_index;
        if (!insert_allocation(a, aligned, pages, &allocation_index)) return 0;
        if (aligned == base && end == extent_end) remove_extent(a, i);
        else if (aligned == base) {
            a->free_extents[i].base = end;
            a->free_extents[i].pages = (extent_end - end) / ORBI_PHYS_PAGE_BYTES;
        } else if (end == extent_end) {
            a->free_extents[i].pages = (aligned - base) / ORBI_PHYS_PAGE_BYTES;
        } else {
            if (!insert_extent(a, i + 1, end, (extent_end - end) / ORBI_PHYS_PAGE_BYTES)) {
                remove_allocation(a, allocation_index);
                return 0;
            }
            a->free_extents[i].pages = (aligned - base) / ORBI_PHYS_PAGE_BYTES;
        }
        *physical_base = aligned;
        return 1;
    }
    return 0;
}
int orbi_phys_free_pages(orbi_phys_allocator *a, uint64_t physical_base,
                         uint64_t pages) {
    uint64_t bytes, end;
    size_t allocation_index = ORBI_PHYS_MAX_ALLOCS, at = 0;
    if (!allocator_valid(a) || pages == 0 ||
        pages > UINT64_MAX / ORBI_PHYS_PAGE_BYTES ||
        (physical_base & (ORBI_PHYS_PAGE_BYTES - 1U)) != 0) return 0;
    bytes = pages * ORBI_PHYS_PAGE_BYTES;
    if (!checked_end(physical_base, bytes, a->physical_limit, &end)) return 0;
    for (size_t i = 0; i < a->allocation_count; ++i)
        if (a->allocations[i].base == physical_base && a->allocations[i].pages == pages) {
            allocation_index = i;
            break;
        }
    if (allocation_index == ORBI_PHYS_MAX_ALLOCS) return 0;
    while (at < a->free_count && a->free_extents[at].base < physical_base) ++at;
    if (at > 0) {
        uint64_t previous_end = a->free_extents[at - 1].base +
                                a->free_extents[at - 1].pages * ORBI_PHYS_PAGE_BYTES;
        if (previous_end > physical_base) return 0;
    }
    if (at < a->free_count && a->free_extents[at].base < end) return 0;
    if (at > 0) {
        orbi_phys_extent *previous = &a->free_extents[at - 1];
        uint64_t previous_end = previous->base + previous->pages * ORBI_PHYS_PAGE_BYTES;
        if (previous_end == physical_base) {
            previous->pages += pages;
            if (at < a->free_count && end == a->free_extents[at].base) {
                previous->pages += a->free_extents[at].pages;
                remove_extent(a, at);
            }
            goto remove_allocation;
        }
    }
    if (at < a->free_count && end == a->free_extents[at].base) {
        a->free_extents[at].base = physical_base;
        a->free_extents[at].pages += pages;
        goto remove_allocation;
    }
    if (!insert_extent(a, at, physical_base, pages)) return 0;
remove_allocation:
    remove_allocation(a, allocation_index);
    return allocator_valid(a);
}
uint64_t orbi_phys_available_pages(const orbi_phys_allocator *a) {
    uint64_t total = 0;
    if (!allocator_valid(a)) return 0;
    for (size_t i = 0; i < a->free_count; ++i) {
        if (a->free_extents[i].pages > UINT64_MAX - total) return 0;
        total += a->free_extents[i].pages;
    }
    return total;
}
