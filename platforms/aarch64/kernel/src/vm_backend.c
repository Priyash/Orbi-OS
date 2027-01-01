#include "vm_backend.h"

static int allocate_pages(void *opaque, uint64_t pages,
                          uint64_t alignment_pages, uint64_t *physical_base) {
    orbi_aarch64_vm_backend_context *c = opaque;
    if (!c || c->poisoned || !c->allocator || !c->mmu) return 0;
    return orbi_aarch64_physical_alloc_pages(c->allocator, pages,
                                             alignment_pages,
                                             c->physical_limit,
                                             physical_base);
}
static int map_page(void *opaque, uint64_t virtual_address,
                    uint64_t physical_address, uint32_t permissions) {
    orbi_aarch64_vm_backend_context *c = opaque;
    uint32_t arch_permissions = 0;
    if (!c || c->poisoned || !c->mmu ||
        (permissions & ~ORBI_VM_FLAGS_KNOWN) != 0) return 0;
    if (permissions & ORBI_VM_READ) arch_permissions |= ORBI_MMU_READ;
    if (permissions & ORBI_VM_WRITE) arch_permissions |= ORBI_MMU_WRITE;
    if (permissions & ORBI_VM_EXECUTE) arch_permissions |= ORBI_MMU_EXECUTE;
    if (permissions & ORBI_VM_USER) arch_permissions |= ORBI_MMU_USER;
    if (permissions & ORBI_VM_DEVICE) arch_permissions |= ORBI_MMU_DEVICE;
    return orbi_aarch64_mmu_map_page(c->mmu, virtual_address,
                                     physical_address, arch_permissions);
}
static void unmap_page(void *opaque, uint64_t virtual_address) {
    orbi_aarch64_vm_backend_context *c = opaque;
    if (!c || c->poisoned || !c->mmu ||
        !orbi_aarch64_mmu_unmap_page(c->mmu, virtual_address)) {
        if (c) c->poisoned = 1;
    }
}
static void free_pages(void *opaque, uint64_t physical_base, uint64_t pages) {
    orbi_aarch64_vm_backend_context *c = opaque;
    if (!c || c->poisoned || !c->allocator) return;
    if (!orbi_aarch64_physical_free_pages(c->allocator, physical_base, pages))
        c->poisoned = 1;
}
int orbi_aarch64_vm_backend_init(orbi_aarch64_vm_backend_context *context,
                                 orbi_aarch64_physical_allocator *allocator,
                                 orbi_aarch64_mmu_context *mmu,
                                 orbi_vm_mapping_backend *backend) {
    if (!context || !allocator || !mmu || !backend || !mmu->storage ||
        mmu->page_capacity == 0 || mmu->page_used == 0 ||
        mmu->page_used > mmu->page_capacity || mmu->physical_limit == 0 ||
        !mmu->invalidate) return 0;
    context->allocator = allocator;
    context->mmu = mmu;
    context->physical_limit = mmu->physical_limit;
    context->poisoned = 0;
    backend->context = context;
    backend->allocate_contiguous = allocate_pages;
    backend->map_page = map_page;
    backend->unmap_page = unmap_page;
    backend->free_contiguous = free_pages;
    return 1;
}
