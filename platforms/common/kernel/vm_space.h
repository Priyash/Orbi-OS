#ifndef ORBI_COMMON_KERNEL_VM_SPACE_H
#define ORBI_COMMON_KERNEL_VM_SPACE_H

#include <stddef.h>
#include <stdint.h>

#define ORBI_VM_PAGE_BYTES 4096ULL
#define ORBI_VM_MAX_REGIONS 256U
#define ORBI_VM_MAX_GUARD_PAGES 16U

#define ORBI_VM_READ    (1U << 0)
#define ORBI_VM_WRITE   (1U << 1)
#define ORBI_VM_EXECUTE (1U << 2)
#define ORBI_VM_USER    (1U << 3)
#define ORBI_VM_DEVICE  (1U << 4)
#define ORBI_VM_FLAGS_KNOWN ((1U << 5) - 1U)

#define ORBI_VM_REGION_ALLOCATED (1U << 0)

typedef struct {
    uint64_t reservation_base;
    uint64_t reservation_bytes;
    uint64_t mapped_base;
    uint64_t mapped_bytes;
    uint32_t permissions;
    uint32_t state;
} orbi_vm_region;

typedef struct {
    uint64_t base;
    uint64_t limit;
    orbi_vm_region regions[ORBI_VM_MAX_REGIONS];
    size_t region_count;
} orbi_vm_space;

/* Manages virtual-address reservations only. It does not allocate physical
 * pages, install PTEs or imply that a mapping is active in hardware. Callers
 * must serialize all operations with a kernel lock; this metadata allocator
 * deliberately does not hide a lock or claim SMP-safe concurrent mutation.
 */
int orbi_vm_space_init(orbi_vm_space *space, uint64_t base, uint64_t limit);
int orbi_vm_space_reserve(orbi_vm_space *space, uint64_t base, uint64_t bytes,
                          uint32_t permissions);
int orbi_vm_space_allocate(orbi_vm_space *space, uint64_t bytes,
                           uint64_t alignment, uint32_t guard_pages,
                           uint32_t permissions, uint64_t *mapped_base);
int orbi_vm_space_release(orbi_vm_space *space, uint64_t mapped_base,
                          uint64_t mapped_bytes);

#endif
