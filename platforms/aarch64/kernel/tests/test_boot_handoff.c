#include "../src/boot_handoff.h"
#include <assert.h>
#include <string.h>

static orbi_aarch64_handoff_v1 h __attribute__((aligned(16)));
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
}
int main(void) {
    prepare();
    assert(orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size) == 1);
    assert(orbi_aarch64_validate_handoff(&h, sizeof(h) - 1, h.stack_base + h.stack_size) == 0);
    h.magic[0] ^= 1; assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size));
    prepare(); h.version++; assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size));
    prepare(); h.size--; assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size));
    prepare(); h.machine = 0x8664; assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size));
    prepare(); h.flags = 1; assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size));
    prepare(); h.reserved = 1; assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size));
    prepare(); h.kernel_entry = h.kernel_base - 1; assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size));
    prepare(); h.kernel_size = UINT64_MAX; assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size));
    prepare(); h.stack_size = 0; assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base));
    prepare(); h.stack_base++; assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size));
    prepare(); assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + 8));
    prepare(); h.stack_base = h.kernel_base; assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size));
    prepare(); h.dtb_size = 0; assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size));
    prepare(); h.dtb_address = UINT64_MAX - 10; h.dtb_size = 100; assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size));
    prepare(); h.dtb_address = h.kernel_base; assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size));
    prepare(); h.dtb_address = h.stack_base; assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size));
    prepare(); h.kernel_base = ORBI_AARCH64_MAX_PHYS; assert(!orbi_aarch64_validate_handoff(&h, sizeof(h), h.stack_base + h.stack_size));
    return 0;
}
