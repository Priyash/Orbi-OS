#include "../src/boot_handoff.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

static orbi_aarch64_handoff_v2 h __attribute__((aligned(16)));
static void prepare(void) {
    memset(&h, 0, sizeof(h));
    memcpy(h.magic, "ORBIAR64", 8);
    h.version = ORBI_AARCH64_HANDOFF_VERSION;
    h.size = ORBI_AARCH64_HANDOFF_BYTES;
    h.machine = ORBI_AARCH64_MACHINE;
    h.kernel_base = 0x40080000;
    h.kernel_size = 0x20000;
    h.kernel_entry = 0x40081000;
    h.stack_base = 0x41000000;
    h.stack_size = 0x10000;
    h.dtb_address = 0x42000000;
    h.dtb_size = 0x10000;
    h.memory_map_address = 0x43000000;
    h.memory_map_size = 40U * 4U;
    h.memory_descriptor_size = 40U;
    h.memory_descriptor_version = 1U;
}
#define REJECT() assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size))
int main(void) {
    prepare();
    assert(orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size) == 1);
    assert(orbi_aarch64_validate_handoff(&h, sizeof(h) - 1, h.stack_base + h.stack_size) == 0);
    h.magic[0] ^= 1; REJECT();
    prepare(); h.version++; REJECT();
    prepare(); h.size--; REJECT();
    prepare(); h.machine = 0x8664; REJECT();
    prepare(); h.flags = 1; REJECT();
    prepare(); h.reserved = 1; REJECT();
    prepare(); h.kernel_entry = h.kernel_base - 1; REJECT();
    prepare(); h.kernel_size = UINT64_MAX; REJECT();
    prepare(); h.kernel_size = ORBI_AARCH64_MAX_KERNEL + 1; REJECT();
    prepare(); h.kernel_entry++; REJECT();
    prepare(); h.kernel_base = ORBI_AARCH64_MAX_PHYS; REJECT();
    prepare(); h.stack_size = 0; REJECT();
    prepare(); h.stack_base++; REJECT();
    prepare(); h.stack_size = 4095; REJECT();
    prepare(); h.stack_size = 4097; REJECT();
    prepare(); h.stack_size = ORBI_AARCH64_MAX_PHYS; REJECT();
    prepare(); assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + 8));
    prepare(); assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size + 16));
    prepare(); assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size - 8));
    prepare(); h.stack_base = h.kernel_base; REJECT();
    prepare(); h.stack_base = h.kernel_base + h.kernel_size - 4096; REJECT();
    prepare(); h.dtb_size = 0; REJECT();
    prepare(); h.dtb_address = 0; REJECT();
    prepare(); h.dtb_address++; REJECT();
    prepare(); h.dtb_size = 39; REJECT();
    prepare(); h.dtb_address = UINT64_MAX - 10; h.dtb_size = 100; REJECT();
    prepare(); h.dtb_address = h.kernel_base; REJECT();
    prepare(); h.dtb_address = h.stack_base; REJECT();
    prepare(); h.dtb_address = h.stack_base + h.stack_size - 8; REJECT();
    prepare(); h.dtb_address = ORBI_AARCH64_MAX_PHYS - 8; h.dtb_size = 40; REJECT();
    prepare(); h.kernel_entry = h.kernel_base + 2; REJECT();
    prepare(); h.kernel_entry = h.kernel_base + h.kernel_size; REJECT();
    prepare(); h.memory_map_address = 0; REJECT();
    prepare(); h.memory_map_address++; REJECT();
    prepare(); h.memory_map_size = 0; REJECT();
    prepare(); h.memory_map_size = 41; REJECT();
    prepare(); h.memory_descriptor_size = 39; REJECT();
    prepare(); h.memory_descriptor_size = 257; REJECT();
    prepare(); h.memory_descriptor_version = 2; REJECT();
    prepare(); h.memory_map_size = 40U * 4097U; REJECT();
    prepare(); h.memory_map_address = ORBI_AARCH64_MAX_PHYS - 16; REJECT();
    prepare(); h.memory_map_address = h.kernel_base; REJECT();
    prepare(); h.memory_map_address = h.stack_base; REJECT();
    prepare(); h.memory_map_address = h.dtb_address; REJECT();
    prepare(); h.memory_map_address = (uint64_t)(uintptr_t)&h; REJECT();
    puts("AArch64 handoff v2 memory-map and adversarial tests: PASS");
    return 0;
}
