#include "vm_space.h"

static int power_of_two(uint64_t value) {
    return value != 0 && (value & (value - 1U)) == 0;
}
static int valid_permissions(uint32_t permissions) {
    if ((permissions & ~ORBI_VM_FLAGS_KNOWN) != 0 ||
        (permissions & ORBI_VM_READ) == 0 ||
        (permissions & (ORBI_VM_WRITE | ORBI_VM_EXECUTE)) ==
            (ORBI_VM_WRITE | ORBI_VM_EXECUTE) ||
        ((permissions & ORBI_VM_DEVICE) != 0 &&
         (permissions & (ORBI_VM_EXECUTE | ORBI_VM_USER)) != 0)) return 0;
    return 1;
}
static int checked_end(uint64_t base, uint64_t bytes, uint64_t *end) {
    if (bytes == 0 || base > UINT64_MAX - bytes) return 0;
    *end = base + bytes;
    return 1;
}
static void copy_region(orbi_vm_region *destination, const orbi_vm_region *source) {
    destination->reservation_base = source->reservation_base;
    destination->reservation_bytes = source->reservation_bytes;
    destination->mapped_base = source->mapped_base;
    destination->mapped_bytes = source->mapped_bytes;
    destination->permissions = source->permissions;
    destination->state = source->state;
}

/* Treat the public bookkeeping structure as untrusted input: every operation
 * revalidates count, ordering, ranges and region state before indexing it. */
static int space_valid(const orbi_vm_space *space) {
    if (!space || space->base < ORBI_VM_PAGE_BYTES ||
        (space->base & (ORBI_VM_PAGE_BYTES - 1U)) != 0 ||
        (space->limit & (ORBI_VM_PAGE_BYTES - 1U)) != 0 ||
        space->base >= space->limit || space->region_count > ORBI_VM_MAX_REGIONS)
        return 0;
    for (size_t i = 0; i < space->region_count; ++i) {
        const orbi_vm_region *region = &space->regions[i];
        uint64_t reservation_end, mapped_end, before, after;
        if (!checked_end(region->reservation_base, region->reservation_bytes,
                         &reservation_end) ||
            !checked_end(region->mapped_base, region->mapped_bytes, &mapped_end) ||
            region->reservation_base < space->base || reservation_end > space->limit ||
            region->mapped_base < region->reservation_base ||
            mapped_end > reservation_end ||
            (region->reservation_base & (ORBI_VM_PAGE_BYTES - 1U)) != 0 ||
            (region->reservation_bytes & (ORBI_VM_PAGE_BYTES - 1U)) != 0 ||
            (region->mapped_base & (ORBI_VM_PAGE_BYTES - 1U)) != 0 ||
            (region->mapped_bytes & (ORBI_VM_PAGE_BYTES - 1U)) != 0 ||
            !valid_permissions(region->permissions)) return 0;
        if (region->state == 0) {
            if (region->mapped_base != region->reservation_base ||
                region->mapped_bytes != region->reservation_bytes) return 0;
        } else if (region->state == ORBI_VM_REGION_ALLOCATED) {
            before = region->mapped_base - region->reservation_base;
            after = reservation_end - mapped_end;
            if (before != after || (before & (ORBI_VM_PAGE_BYTES - 1U)) != 0)
                return 0;
        } else {
            return 0;
        }
        if (i != 0) {
            uint64_t previous_end;
            if (!checked_end(space->regions[i - 1].reservation_base,
                             space->regions[i - 1].reservation_bytes,
                             &previous_end) ||
                previous_end > region->reservation_base) return 0;
        }
    }
    return 1;
}
static int insert_region(orbi_vm_space *space, const orbi_vm_region *region) {
    size_t at = 0;
    uint64_t end;
    if (!space || !region || space->region_count >= ORBI_VM_MAX_REGIONS ||
        !checked_end(region->reservation_base, region->reservation_bytes, &end) ||
        region->reservation_base < space->base || end > space->limit) return 0;
    while (at < space->region_count &&
           space->regions[at].reservation_base < region->reservation_base) ++at;
    if (at > 0) {
        uint64_t previous_end;
        if (!checked_end(space->regions[at - 1].reservation_base,
                         space->regions[at - 1].reservation_bytes, &previous_end) ||
            previous_end > region->reservation_base) return 0;
    }
    if (at < space->region_count &&
        end > space->regions[at].reservation_base) return 0;
    for (size_t i = space->region_count; i > at; --i)
        copy_region(&space->regions[i], &space->regions[i - 1]);
    copy_region(&space->regions[at], region);
    ++space->region_count;
    return 1;
}

int orbi_vm_space_init(orbi_vm_space *space, uint64_t base, uint64_t limit) {
    if (!space) return 0;
    space->base = 0;
    space->limit = 0;
    space->region_count = 0;
    if (base < ORBI_VM_PAGE_BYTES ||
        (base & (ORBI_VM_PAGE_BYTES - 1U)) != 0 ||
        (limit & (ORBI_VM_PAGE_BYTES - 1U)) != 0 ||
        base >= limit) return 0;
    space->base = base;
    space->limit = limit;
    return 1;
}

int orbi_vm_space_reserve(orbi_vm_space *space, uint64_t base, uint64_t bytes,
                          uint32_t permissions) {
    uint64_t end, rounded;
    orbi_vm_region region;
    if (!space_valid(space) || !valid_permissions(permissions) ||
        (base & (ORBI_VM_PAGE_BYTES - 1U)) != 0 ||
        !checked_end(base, bytes, &end) || end > UINT64_MAX - (ORBI_VM_PAGE_BYTES - 1U))
        return 0;
    rounded = (bytes + ORBI_VM_PAGE_BYTES - 1U) & ~(ORBI_VM_PAGE_BYTES - 1U);
    region.reservation_base = base;
    region.reservation_bytes = rounded;
    region.mapped_base = base;
    region.mapped_bytes = rounded;
    region.permissions = permissions;
    region.state = 0;
    return insert_region(space, &region);
}

int orbi_vm_space_allocate(orbi_vm_space *space, uint64_t bytes,
                           uint64_t alignment, uint32_t guard_pages,
                           uint32_t permissions, uint64_t *mapped_base) {
    uint64_t rounded, guard_bytes, total;
    if (!mapped_base) return 0;
    *mapped_base = 0;
    if (!space_valid(space) || bytes == 0 ||
        !power_of_two(alignment) || alignment < ORBI_VM_PAGE_BYTES ||
        guard_pages > ORBI_VM_MAX_GUARD_PAGES || !valid_permissions(permissions) ||
        bytes > UINT64_MAX - (ORBI_VM_PAGE_BYTES - 1U)) return 0;
    rounded = (bytes + ORBI_VM_PAGE_BYTES - 1U) & ~(ORBI_VM_PAGE_BYTES - 1U);
    guard_bytes = (uint64_t)guard_pages * ORBI_VM_PAGE_BYTES;
    if (rounded > UINT64_MAX - guard_bytes ||
        rounded + guard_bytes > UINT64_MAX - guard_bytes) return 0;
    total = rounded + 2U * guard_bytes;

    {
        uint64_t cursor = space->base;
        for (size_t i = 0; i <= space->region_count; ++i) {
            uint64_t gap_end = i == space->region_count
                ? space->limit : space->regions[i].reservation_base;
            uint64_t candidate, reservation_base, reservation_end;
            if (cursor <= UINT64_MAX - guard_bytes) {
                uint64_t minimum_mapped = cursor + guard_bytes;
                if (minimum_mapped <= UINT64_MAX - (alignment - 1U)) {
                    candidate = (minimum_mapped + alignment - 1U) & ~(alignment - 1U);
                    reservation_base = candidate - guard_bytes;
                    if (reservation_base >= cursor &&
                        reservation_base <= UINT64_MAX - total) {
                        reservation_end = reservation_base + total;
                        if (reservation_end <= gap_end) {
                            orbi_vm_region region = {
                                reservation_base, total, candidate, rounded,
                                permissions, ORBI_VM_REGION_ALLOCATED
                            };
                            if (insert_region(space, &region)) {
                                *mapped_base = candidate;
                                return 1;
                            }
                            return 0;
                        }
                    }
                }
            }
            if (i < space->region_count) {
                if (!checked_end(space->regions[i].reservation_base,
                                 space->regions[i].reservation_bytes, &cursor)) return 0;
            }
        }
    }
    return 0;
}

int orbi_vm_space_release(orbi_vm_space *space, uint64_t mapped_base,
                          uint64_t mapped_bytes) {
    if (!space_valid(space) || mapped_base == 0 || mapped_bytes == 0) return 0;
    for (size_t i = 0; i < space->region_count; ++i) {
        orbi_vm_region *region = &space->regions[i];
        if (region->mapped_base == mapped_base && region->mapped_bytes == mapped_bytes &&
            region->state == ORBI_VM_REGION_ALLOCATED) {
            for (size_t j = i + 1; j < space->region_count; ++j)
                copy_region(&space->regions[j - 1], &space->regions[j]);
            --space->region_count;
            return 1;
        }
    }
    return 0;
}
