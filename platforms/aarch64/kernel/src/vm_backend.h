#ifndef ORBI_AARCH64_VM_BACKEND_H
#define ORBI_AARCH64_VM_BACKEND_H
#include "../../../common/kernel/vm_mapping.h"
#include "mmu.h"

/* AArch64 adapter for the common transactional VM mapper. The MMU context
 * must already have a live, synchronous inner-shareable TLB invalidator.
 * Any impossible unmap failure poisons this backend permanently; physical
 * pages are leaked rather than recycled behind a potentially stale PTE.
 */
typedef struct {
    orbi_aarch64_physical_allocator *allocator;
    orbi_aarch64_mmu_context *mmu;
    uint64_t physical_limit;
    uint32_t poisoned;
} orbi_aarch64_vm_backend_context;

int orbi_aarch64_vm_backend_init(orbi_aarch64_vm_backend_context *context,
                                 orbi_aarch64_physical_allocator *allocator,
                                 orbi_aarch64_mmu_context *mmu,
                                 orbi_vm_mapping_backend *backend);
#endif
