#include "../cpu_local.h"
#include <assert.h>
#include <stdio.h>

int main(void) {
    orbi_arch_info arch = {
        ORBI_ARCH_ABI_VERSION, sizeof(orbi_arch_info), ORBI_ARCH_MACHINE_AARCH64,
        4096, ORBI_ARCH_FEATURE_TIMER | ORBI_ARCH_FEATURE_INTERRUPTS |
        ORBI_ARCH_FEATURE_SMP | ORBI_ARCH_FEATURE_CACHE_MAINT,
        1ULL << 48, 1ULL << 48, 100000000ULL, 64, 8, 256, 0
    };
    orbi_cpu_local_v1 cpu = {
        ORBI_CPU_LOCAL_VERSION, ORBI_CPU_LOCAL_BYTES, 0, ORBI_CPU_LOCAL_ONLINE,
        0x10000, 0x20000, 0x4000, 0x30000, 0x4000, 0x40000, 0x4000,
        0x50000, 1, 0, 0, {0, 0}
    };
    assert(orbi_cpu_local_validate(&cpu, &arch));
    cpu.interrupt_stack_base = 0x22000;
    assert(!orbi_cpu_local_validate(&cpu, &arch));
    cpu.interrupt_stack_base = 0x30000;
    cpu.kernel_stack_base = arch.virtual_address_limit - 4096;
    assert(!orbi_cpu_local_validate(&cpu, &arch));
    cpu.kernel_stack_base = 0x20000;
    cpu.self_address = 0x20001;
    assert(!orbi_cpu_local_validate(&cpu, &arch));
    cpu.self_address = 0x10000;
    cpu.interrupt_depth = ORBI_CPU_LOCAL_MAX_INTERRUPT_DEPTH + 1;
    assert(!orbi_cpu_local_validate(&cpu, &arch));
    cpu.interrupt_depth = 0;
    cpu.reserved[1] = 1;
    assert(!orbi_cpu_local_validate(&cpu, &arch));
    cpu.reserved[1] = 0;
    cpu.flags = 0;
    cpu.current_thread = 0;
    cpu.online_generation = 0;
    assert(orbi_cpu_local_validate(&cpu, &arch));
    cpu.flags = ORBI_CPU_LOCAL_IDLE;
    assert(!orbi_cpu_local_validate(&cpu, &arch));
    puts("Common per-CPU local state and stack-isolation contract tests: PASS");
    return 0;
}
