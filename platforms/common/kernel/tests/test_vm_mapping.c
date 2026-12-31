#include "../vm_mapping.h"
#include <assert.h>
#include <stdint.h>
#include <stdio.h>

typedef struct {
    uint64_t next_pa;
    unsigned allocs, frees, maps, unmaps, fail_map_at;
    int fail_alloc;
} fake;
static int alloc(void *p, uint64_t pages, uint64_t align, uint64_t *pa) {
    fake *f = p; (void)align; ++f->allocs;
    if (f->fail_alloc) return 0;
    *pa = f->next_pa; f->next_pa += pages * ORBI_VM_PAGE_BYTES; return 1;
}
static int map(void *p, uint64_t va, uint64_t pa, uint32_t flags) {
    fake *f = p; (void)va; (void)pa; (void)flags;
    ++f->maps; return f->fail_map_at == 0 || f->maps != f->fail_map_at;
}
static void unmap(void *p, uint64_t va) { fake *f = p; (void)va; ++f->unmaps; }
static void free_pages(void *p, uint64_t pa, uint64_t pages) {
    fake *f = p; (void)pa; (void)pages; ++f->frees;
}
int main(void) {
    orbi_vm_space space;
    fake f = {.next_pa = 0x400000};
    orbi_vm_mapping_backend b = {&f, alloc, map, unmap, free_pages};
    orbi_vm_mapping m;
    assert(orbi_vm_space_init(&space, 0x100000, 0x1000000));
    f.fail_alloc = 1;
    assert(!orbi_vm_map_allocate(&space, &b, 3 * 4096, 4096, 1,
                                 ORBI_VM_READ | ORBI_VM_WRITE, &m));
    assert(space.region_count == 0 && f.frees == 0 && f.maps == 0);
    f.fail_alloc = 0; f.fail_map_at = 3; f.maps = 0;
    assert(!orbi_vm_map_allocate(&space, &b, 4 * 4096, 4096, 1,
                                 ORBI_VM_READ | ORBI_VM_WRITE, &m));
    assert(space.region_count == 0 && f.maps == 3 && f.unmaps == 2 && f.frees == 1);
    f.fail_map_at = 0; f.maps = 0;
    assert(orbi_vm_map_allocate(&space, &b, 3 * 4096, 8192, 1,
                                ORBI_VM_READ | ORBI_VM_WRITE, &m));
    assert(m.active == 1 && m.bytes == 3 * 4096 && space.region_count == 1);
    assert(orbi_vm_map_release(&space, &b, &m));
    assert(m.active == 0 && space.region_count == 0);
    assert(f.maps == 3 && f.unmaps == 5 && f.frees == 2);
    assert(!orbi_vm_map_release(&space, &b, &m));
    assert(orbi_vm_map_allocate(&space, &b, 4096, 4096, 0, ORBI_VM_READ, &m));
    space.regions[0].mapped_bytes = 0; /* simulate corrupted reservation metadata */
    {
        unsigned prior_frees = f.frees;
        assert(!orbi_vm_map_release(&space, &b, &m));
        assert(f.frees == prior_frees && m.active == 0);
    }
    {
        orbi_vm_mapping_backend bad = b; bad.unmap_page = 0;
        assert(!orbi_vm_map_allocate(&space, &bad, 4096, 4096, 0, ORBI_VM_READ, &m));
        assert(space.region_count == 1); /* prior deliberately corrupted region remains quarantined */
    }
    puts("Common VM transactional mapping tests: PASS");
    return 0;
}
