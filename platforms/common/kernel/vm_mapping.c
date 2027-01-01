#include "vm_mapping.h"

static void clear_mapping(orbi_vm_mapping *mapping) {
    mapping->virtual_base = 0;
    mapping->physical_base = 0;
    mapping->bytes = 0;
    mapping->permissions = 0;
    mapping->guard_pages = 0;
    mapping->active = 0;
}

static int backend_valid(const orbi_vm_mapping_backend *b) {
    return b && b->allocate_contiguous && b->map_page &&
           b->unmap_page && b->free_contiguous;
}

int orbi_vm_map_allocate(orbi_vm_space *space,
                         const orbi_vm_mapping_backend *backend,
                         uint64_t bytes, uint64_t alignment,
                         uint32_t guard_pages, uint32_t permissions,
                         orbi_vm_mapping *mapping) {
    uint64_t va = 0, pa = 0, rounded, pages, mapped = 0;
    int allocated;
    if (!mapping) return 0;
    clear_mapping(mapping);
    if (!space || !backend_valid(backend) || bytes == 0 ||
        bytes > UINT64_MAX - (ORBI_VM_PAGE_BYTES - 1U)) return 0;
    rounded = (bytes + ORBI_VM_PAGE_BYTES - 1U) & ~(ORBI_VM_PAGE_BYTES - 1U);
    pages = rounded / ORBI_VM_PAGE_BYTES;
    if (!orbi_vm_space_allocate(space, rounded, alignment, guard_pages,
                                permissions, &va)) return 0;
    allocated = backend->allocate_contiguous(backend->context, pages, 1, &pa);
    if (!allocated || (pa & (ORBI_VM_PAGE_BYTES - 1U)) != 0 ||
        pages > (UINT64_MAX - pa) / ORBI_VM_PAGE_BYTES) {
        if (allocated) backend->free_contiguous(backend->context, pa, pages);
        (void)orbi_vm_space_release(space, va, rounded);
        return 0;
    }
    while (mapped < pages) {
        uint64_t offset = mapped * ORBI_VM_PAGE_BYTES;
        if (!backend->map_page(backend->context, va + offset, pa + offset,
                               permissions)) break;
        ++mapped;
    }
    if (mapped != pages) {
        while (mapped != 0) {
            --mapped;
            backend->unmap_page(backend->context,
                                va + mapped * ORBI_VM_PAGE_BYTES);
        }
        backend->free_contiguous(backend->context, pa, pages);
        (void)orbi_vm_space_release(space, va, rounded);
        return 0;
    }
    mapping->virtual_base = va;
    mapping->physical_base = pa;
    mapping->bytes = rounded;
    mapping->permissions = permissions;
    mapping->guard_pages = guard_pages;
    mapping->active = 1;
    return 1;
}

int orbi_vm_map_release(orbi_vm_space *space,
                        const orbi_vm_mapping_backend *backend,
                        orbi_vm_mapping *mapping) {
    uint64_t pages;
    if (!space || !backend_valid(backend) || !mapping || mapping->active != 1 ||
        mapping->virtual_base == 0 || mapping->bytes == 0 ||
        (mapping->virtual_base & (ORBI_VM_PAGE_BYTES - 1U)) != 0 ||
        (mapping->physical_base & (ORBI_VM_PAGE_BYTES - 1U)) != 0 ||
        (mapping->bytes & (ORBI_VM_PAGE_BYTES - 1U)) != 0 ||
        mapping->bytes / ORBI_VM_PAGE_BYTES >
            (UINT64_MAX - mapping->physical_base) / ORBI_VM_PAGE_BYTES)
        return 0;
    pages = mapping->bytes / ORBI_VM_PAGE_BYTES;
    for (uint64_t i = pages; i != 0; --i)
        backend->unmap_page(backend->context,
                            mapping->virtual_base + (i - 1U) * ORBI_VM_PAGE_BYTES);
    if (!orbi_vm_space_release(space, mapping->virtual_base, mapping->bytes)) {
        /* Prefer a physical-page leak to reusing memory behind stale metadata. */
        mapping->active = 0;
        return 0;
    }
    backend->free_contiguous(backend->context, mapping->physical_base, pages);
    *mapping = (orbi_vm_mapping){0};
    return 1;
}
