#ifndef ORBI_COMMON_KERNEL_VM_MAPPING_H
#define ORBI_COMMON_KERNEL_VM_MAPPING_H
#include <stdint.h>
#include "vm_space.h"

typedef struct {
    void *context;
    int (*allocate_contiguous)(void *context, uint64_t pages,
                               uint64_t alignment_pages, uint64_t *physical_base);
    /* A failed map must leave the requested VA unmapped. */
    int (*map_page)(void *context, uint64_t virtual_address,
                    uint64_t physical_address, uint32_t permissions);
    /* Must complete local and required remote TLB invalidation before return. */
    void (*unmap_page)(void *context, uint64_t virtual_address);
    /* Must free the exact allocation returned by allocate_contiguous. */
    void (*free_contiguous)(void *context, uint64_t physical_base, uint64_t pages);
} orbi_vm_mapping_backend;

typedef struct {
    uint64_t virtual_base;
    uint64_t physical_base;
    uint64_t bytes;
    uint32_t permissions;
    uint32_t guard_pages;
    uint32_t active;
} orbi_vm_mapping;

/* Caller must externally serialize VM and physical allocator operations.
 * Backend unmap/free callbacks must be infallible. A successful allocation
 * must return a page-aligned contiguous extent. */
int orbi_vm_map_allocate(orbi_vm_space *space,
                         const orbi_vm_mapping_backend *backend,
                         uint64_t bytes, uint64_t alignment,
                         uint32_t guard_pages, uint32_t permissions,
                         orbi_vm_mapping *mapping);
int orbi_vm_map_release(orbi_vm_space *space,
                        const orbi_vm_mapping_backend *backend,
                        orbi_vm_mapping *mapping);
#endif
