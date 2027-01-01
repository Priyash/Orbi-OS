#include "../src/vm_backend.h"
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define DESC_BYTES ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_BYTES
static uint8_t memory_map[DESC_BYTES];
static uint64_t page_tables[32U * ORBI_AARCH64_MMU_ENTRIES_PER_TABLE]
    __attribute__((aligned(ORBI_AARCH64_MMU_PAGE_BYTES)));
static uint64_t constrained_tables[4U * ORBI_AARCH64_MMU_ENTRIES_PER_TABLE]
    __attribute__((aligned(ORBI_AARCH64_MMU_PAGE_BYTES)));
static void put32(size_t o, uint32_t v) {
    for (size_t i=0;i<4;i++) memory_map[o+i]=(uint8_t)(v>>(i*8U));
}
static void put64(size_t o, uint64_t v) {
    for (size_t i=0;i<8;i++) memory_map[o+i]=(uint8_t)(v>>(i*8U));
}
static void invalidate(void *p, uint64_t va) {
    uint64_t *calls=p; (void)va; ++*calls;
}
int main(void) {
    orbi_aarch64_physical_allocator allocator;
    orbi_aarch64_mmu_context mmu;
    orbi_aarch64_vm_backend_context context;
    orbi_vm_mapping_backend backend;
    orbi_vm_space space;
    orbi_vm_mapping mapping;
    uint64_t invalidations=0, physical=0, available;
    put32(0, ORBI_AARCH64_EFI_CONVENTIONAL_MEMORY);
    put64(8, 0x1000000); put64(24, 128);
    assert(orbi_aarch64_physical_allocator_init(&allocator,memory_map,
        sizeof(memory_map),DESC_BYTES,ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_VERSION,0,0));
    assert(orbi_aarch64_mmu_init(&mmu,page_tables,0x800000,32));
    assert(orbi_aarch64_mmu_set_tlb_invalidator(&mmu,invalidate,&invalidations));
    assert(orbi_aarch64_vm_backend_init(&context,&allocator,&mmu,&backend));
    assert(orbi_vm_space_init(&space,0x40000000,0x50000000));
    available=orbi_aarch64_physical_available_pages(&allocator);
    assert(orbi_vm_map_allocate(&space,&backend,2*4096,4096,1,
        ORBI_VM_READ|ORBI_VM_WRITE,&mapping));
    assert(mapping.active && space.region_count==1);
    assert(orbi_aarch64_mmu_translate(&mmu,mapping.virtual_base,&physical,0));
    assert(physical==mapping.physical_base);
    assert(orbi_aarch64_mmu_translate(&mmu,mapping.virtual_base+4096,&physical,0));
    assert(physical==mapping.physical_base+4096);
    assert(orbi_aarch64_physical_available_pages(&allocator)==available-2);
    assert(orbi_vm_map_release(&space,&backend,&mapping));
    assert(!mapping.active && space.region_count==0);
    assert(invalidations==4); /* two map maintenance callbacks + two unmaps */
    assert(orbi_aarch64_physical_available_pages(&allocator)==available);
    assert(!context.poisoned);
    /* Force a second-page page-table allocation failure across a 2MB boundary.
       The first page must be unmapped and its physical allocation reclaimed. */
    {
        orbi_aarch64_physical_allocator allocator2;
        orbi_aarch64_mmu_context mmu2;
        orbi_aarch64_vm_backend_context context2;
        orbi_vm_mapping_backend backend2;
        orbi_vm_space space2;
        orbi_vm_mapping mapping2;
        uint64_t invalidations2 = 0;
        uint64_t before_pages;
        assert(orbi_aarch64_physical_allocator_init(&allocator2, memory_map,
            sizeof(memory_map), DESC_BYTES,
            ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_VERSION, 0, 0));
        assert(orbi_aarch64_mmu_init(&mmu2, constrained_tables, 0x900000, 4));
        assert(orbi_aarch64_mmu_set_tlb_invalidator(&mmu2, invalidate, &invalidations2));
        assert(orbi_aarch64_vm_backend_init(&context2, &allocator2, &mmu2, &backend2));
        assert(orbi_vm_space_init(&space2, 0x401ff000, 0x40300000));
        before_pages = orbi_aarch64_physical_available_pages(&allocator2);
        assert(!orbi_vm_map_allocate(&space2, &backend2, 2 * 4096, 4096, 0,
                                     ORBI_VM_READ | ORBI_VM_WRITE, &mapping2));
        assert(!mapping2.active && space2.region_count == 0);
        assert(invalidations2 == 2); /* first map and rollback unmap */
        assert(orbi_aarch64_physical_available_pages(&allocator2) == before_pages);
        assert(!context2.poisoned);
        assert(!orbi_aarch64_mmu_translate(&mmu2, 0x401ff000, &physical, 0));
    }
    puts("AArch64 VM/physical allocator/MMU backend integration: PASS");
    return 0;
}
