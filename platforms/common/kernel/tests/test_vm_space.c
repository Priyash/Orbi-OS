#include "../vm_space.h"
#include <assert.h>
#include <stdint.h>
#include <stdio.h>

int main(void) {
    orbi_vm_space space;
    uint64_t a = 0, b = 0, c = 0;
    assert(orbi_vm_space_init(&space, 0x100000, 0x2000000));
    assert(!orbi_vm_space_init(&space, 0, 0x2000000));
    assert(!orbi_vm_space_init(&space, 0x100001, 0x2000000));
    assert(orbi_vm_space_init(&space, 0x100000, 0x2000000));
    assert(!orbi_vm_space_reserve(&space, 0x100000, 0x2000,
                                  ORBI_VM_READ | ORBI_VM_WRITE | ORBI_VM_EXECUTE));
    assert(orbi_vm_space_reserve(&space, 0x100000, 0x3000,
                                 ORBI_VM_READ | ORBI_VM_EXECUTE));
    assert(!orbi_vm_space_reserve(&space, 0x102000, 0x2000, ORBI_VM_READ));
    {
        size_t saved_count = space.region_count;
        uint64_t rejected = 0xdeadbeefULL;
        space.region_count = ORBI_VM_MAX_REGIONS + 1U;
        assert(!orbi_vm_space_allocate(&space, 0x1000, 0x1000, 0,
                                       ORBI_VM_READ, &rejected));
        assert(rejected == 0);
        assert(!orbi_vm_space_release(&space, 0x100000, 0x3000));
        space.region_count = saved_count;
        space.regions[0].reservation_bytes = 0;
        assert(!orbi_vm_space_reserve(&space, 0x180000, 0x1000, ORBI_VM_READ));
        space.regions[0].reservation_bytes = 0x3000;
    }
    assert(!orbi_vm_space_reserve(&space, 0x1ffff00, 0x4000, ORBI_VM_READ));
    assert(orbi_vm_space_allocate(&space, 0x5000, 0x10000, 1,
                                  ORBI_VM_READ | ORBI_VM_WRITE, &a));
    assert((a & 0xffffU) == 0);
    assert(a >= 0x100000 + 0x3000 + ORBI_VM_PAGE_BYTES);
    assert(orbi_vm_space_allocate(&space, 0x1000, 0x1000, 2,
                                  ORBI_VM_READ | ORBI_VM_EXECUTE, &b));
    assert(b < a); /* first-fit may use the smaller gap before the first mapping */
    {
        orbi_vm_region saved = space.regions[0];
        space.regions[0].state = 0x80U;
        assert(!orbi_vm_space_release(&space, a, 0x5000));
        space.regions[0] = saved;
        saved = space.regions[1];
        space.regions[1].reservation_base = space.regions[0].reservation_base;
        assert(!orbi_vm_space_reserve(&space, 0x180000, 0x1000, ORBI_VM_READ));
        space.regions[1] = saved;
    }
    assert(!orbi_vm_space_allocate(&space, 0x1000, 0x1000, 0,
                                   ORBI_VM_READ | ORBI_VM_WRITE |
                                   ORBI_VM_EXECUTE, &c));
    assert(c == 0);
    assert(!orbi_vm_space_allocate(&space, 0x1000, 0x1000, 17,
                                   ORBI_VM_READ, &c));
    assert(!orbi_vm_space_allocate(&space, UINT64_MAX, 0x1000, 0,
                                   ORBI_VM_READ, &c));
    assert(!orbi_vm_space_allocate(&space, 0x1000, 0x3000, 0,
                                   ORBI_VM_READ, &c));
    assert(!orbi_vm_space_allocate(&space, 0x1000, 0x1000, 0,
                                   ORBI_VM_READ | ORBI_VM_DEVICE |
                                   ORBI_VM_EXECUTE, &c));
    assert(!orbi_vm_space_release(&space, a, 0x4000));
    assert(orbi_vm_space_release(&space, a, 0x5000));
    assert(!orbi_vm_space_release(&space, a, 0x5000));
    assert(orbi_vm_space_allocate(&space, 0x5000, 0x10000, 1,
                                  ORBI_VM_READ | ORBI_VM_WRITE, &c));
    assert(c == a);
    assert(space.region_count == 3);
    {
        orbi_vm_space full;
        uint64_t address = 0;
        assert(orbi_vm_space_init(&full, 0x1000, 0x1000000));
        for (size_t i = 0; i < ORBI_VM_MAX_REGIONS; ++i) {
            uint64_t base = 0x1000 + (uint64_t)i * 0x2000;
            assert(orbi_vm_space_reserve(&full, base, 0x1000, ORBI_VM_READ));
        }
        assert(full.region_count == ORBI_VM_MAX_REGIONS);
        assert(!orbi_vm_space_reserve(&full, 0x900000, 0x1000, ORBI_VM_READ));
        address = 0xdeadbeefULL;
        assert(!orbi_vm_space_allocate(&full, 0x1000, 0x1000, 0,
                                       ORBI_VM_READ, &address));
        assert(address == 0);
    }
    puts("Common virtual-address reservation and guard-page tests: PASS");
    return 0;
}
