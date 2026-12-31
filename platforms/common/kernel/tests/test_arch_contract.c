#include "../arch.h"
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

static int counter(void *ctx, uint64_t *out) { (void)ctx; *out = 7; return 1; }
static int frequency(void *ctx, uint64_t *out) { (void)ctx; *out = 1000000; return 1; }
static int deadline(void *ctx, uint64_t at) { (void)ctx; return at != 0; }
static int init_irq(void *ctx, const void *table, size_t bytes) {
    (void)ctx; return table != 0 && bytes != 0;
}
static int irq(void *ctx, uint32_t number) { (void)ctx; return number < 128; }
static int cpu_start(void *ctx, uint32_t cpu, uint64_t entry,
                     uint64_t stack, uint64_t arg) {
    (void)ctx; (void)arg; return cpu != 0 && entry != 0 && stack != 0;
}
static int set_cpu_local(void *ctx, uint64_t address) { (void)ctx; return address != 0; }
static int get_cpu_local(void *ctx, uint64_t *address) { (void)ctx; if (!address) return 0; *address = 0x10000; return 1; }
static int switch_context(void *ctx, void *out, const void *in) {
    (void)ctx; return out != 0 && in != 0;
}
static void cache(void *ctx, uint64_t address, uint64_t bytes) {
    (void)ctx; (void)address; (void)bytes;
}

int main(void) {
    orbi_arch_info info = {
        ORBI_ARCH_ABI_VERSION, sizeof(orbi_arch_info), ORBI_ARCH_MACHINE_AARCH64,
        4096, ORBI_ARCH_FEATURE_TIMER | ORBI_ARCH_FEATURE_INTERRUPTS |
        ORBI_ARCH_FEATURE_SMP | ORBI_ARCH_FEATURE_CACHE_MAINT,
        1ULL << 48, 1ULL << 48, 100000000ULL, 64, 8, 256, 0
    };
    orbi_arch_ops ops;
    memset(&ops, 0, sizeof(ops));
    ops.version = ORBI_ARCH_ABI_VERSION;
    ops.size = sizeof(ops);
    ops.read_counter = counter;
    ops.read_counter_frequency = frequency;
    ops.timer_set_deadline = deadline;
    ops.interrupt_controller_init = init_irq;
    ops.irq_mask = irq;
    ops.irq_unmask = irq;
    ops.irq_acknowledge = irq;
    ops.irq_end = irq;
    ops.cpu_start = cpu_start;
    ops.cpu_local_set = set_cpu_local;
    ops.cpu_local_get = get_cpu_local;
    ops.context_switch = switch_context;
    ops.cache_clean = cache;
    ops.cache_invalidate = cache;
    ops.cache_sync_instruction = cache;

    assert(sizeof(orbi_arch_info) == 64U);
    assert(sizeof(orbi_arch_memory_region) == 24U);
    {
        orbi_arch_memory_region region = {0x1000, 0x2000, ORBI_ARCH_MEMORY_RAM,
                                          ORBI_ARCH_MEMORY_READ | ORBI_ARCH_MEMORY_WRITE};
        assert(orbi_arch_memory_region_validate(&region, &info));
        region.attributes |= ORBI_ARCH_MEMORY_EXECUTE;
        assert(!orbi_arch_memory_region_validate(&region, &info));
        region.attributes = ORBI_ARCH_MEMORY_READ | ORBI_ARCH_MEMORY_DEVICE;
        region.kind = ORBI_ARCH_MEMORY_MMIO;
        assert(orbi_arch_memory_region_validate(&region, &info));
        region.attributes = ORBI_ARCH_MEMORY_READ;
        assert(!orbi_arch_memory_region_validate(&region, &info));
        region.kind = ORBI_ARCH_MEMORY_RAM;
        region.attributes = ORBI_ARCH_MEMORY_READ;
        region.base = info.physical_address_limit - 0x1000;
        region.bytes = 0x2000;
        assert(!orbi_arch_memory_region_validate(&region, &info));
    }
    assert(orbi_arch_info_validate(&info));
    assert(orbi_arch_ops_validate(&info, &ops));
    info.machine = ORBI_ARCH_MACHINE_X86_64;
    assert(orbi_arch_info_validate(&info));
    info.machine = ORBI_ARCH_MACHINE_RISCV64;
    assert(orbi_arch_info_validate(&info));
    info.machine = ORBI_ARCH_MACHINE_AARCH64;
    ops.cpu_start = 0;
    assert(!orbi_arch_ops_validate(&info, &ops));
    ops.cpu_start = cpu_start;
    ops.cpu_local_get = 0;
    assert(!orbi_arch_ops_validate(&info, &ops));
    ops.cpu_local_get = get_cpu_local;

    info.machine = 0x8664U;
    assert(!orbi_arch_info_validate(&info));
    info.machine = ORBI_ARCH_MACHINE_X86_64;
    info.physical_address_limit = 1ULL << 53;
    assert(!orbi_arch_info_validate(&info));
    info.physical_address_limit = 1ULL << 48;
    info.features |= 1ULL << 63;
    assert(!orbi_arch_info_validate(&info));
    info.features &= ORBI_ARCH_FEATURE_KNOWN;
    info.cache_line_bytes = 48;
    assert(!orbi_arch_info_validate(&info));
    info.cache_line_bytes = 64;
    info.reserved = 1;
    assert(!orbi_arch_info_validate(&info));

    puts("Architecture-neutral kernel ABI and backend contract tests: PASS");
    return 0;
}
