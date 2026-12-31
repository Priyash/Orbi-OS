#ifndef ORBI_COMMON_KERNEL_CPU_LOCAL_H
#define ORBI_COMMON_KERNEL_CPU_LOCAL_H

#include "arch.h"

#define ORBI_CPU_LOCAL_VERSION 1U
#define ORBI_CPU_LOCAL_PAGE_BYTES 4096U
#define ORBI_CPU_LOCAL_BYTES 104U
#define ORBI_CPU_LOCAL_MAX_STACK_BYTES (1024U * 1024U)
#define ORBI_CPU_LOCAL_MAX_INTERRUPT_DEPTH 64U
#define ORBI_CPU_LOCAL_MAX_PREEMPT_DEPTH 65535U

#define ORBI_CPU_LOCAL_ONLINE (1U << 0)
#define ORBI_CPU_LOCAL_IDLE   (1U << 1)
#define ORBI_CPU_LOCAL_PANIC  (1U << 2)
#define ORBI_CPU_LOCAL_FLAGS_KNOWN (ORBI_CPU_LOCAL_ONLINE | ORBI_CPU_LOCAL_IDLE | ORBI_CPU_LOCAL_PANIC)

typedef struct {
    uint32_t version;
    uint32_t size;
    uint32_t cpu_id;
    uint32_t flags;
    uint64_t self_address;
    uint64_t kernel_stack_base;
    uint64_t kernel_stack_bytes;
    uint64_t interrupt_stack_base;
    uint64_t interrupt_stack_bytes;
    uint64_t scheduler_stack_base;
    uint64_t scheduler_stack_bytes;
    uint64_t current_thread;
    uint64_t online_generation;
    uint32_t preempt_disable_depth;
    uint32_t interrupt_depth;
    uint32_t reserved[2];
} orbi_cpu_local_v1;

static inline int orbi_cpu_local_range_valid(uint64_t base, uint64_t bytes,
                                             uint64_t virtual_limit) {
    return bytes >= 2U * ORBI_CPU_LOCAL_PAGE_BYTES &&
           bytes <= ORBI_CPU_LOCAL_MAX_STACK_BYTES &&
           (base & (ORBI_CPU_LOCAL_PAGE_BYTES - 1U)) == 0 &&
           base < virtual_limit && bytes <= virtual_limit - base;
}

static inline int orbi_cpu_local_validate(const orbi_cpu_local_v1 *cpu,
                                          const orbi_arch_info *arch) {
    uint64_t kernel_end, interrupt_end, scheduler_end;
    if (!cpu || !orbi_arch_info_validate(arch) ||
        cpu->version != ORBI_CPU_LOCAL_VERSION ||
        cpu->size != ORBI_CPU_LOCAL_BYTES ||
        cpu->cpu_id >= arch->max_cpus ||
        (cpu->flags & ~ORBI_CPU_LOCAL_FLAGS_KNOWN) != 0 ||
        cpu->self_address == 0 || (cpu->self_address & 15U) != 0 ||
        cpu->self_address >= arch->virtual_address_limit ||
        !orbi_cpu_local_range_valid(cpu->kernel_stack_base, cpu->kernel_stack_bytes,
                                    arch->virtual_address_limit) ||
        !orbi_cpu_local_range_valid(cpu->interrupt_stack_base, cpu->interrupt_stack_bytes,
                                    arch->virtual_address_limit) ||
        !orbi_cpu_local_range_valid(cpu->scheduler_stack_base, cpu->scheduler_stack_bytes,
                                    arch->virtual_address_limit) ||
        cpu->preempt_disable_depth > ORBI_CPU_LOCAL_MAX_PREEMPT_DEPTH ||
        cpu->interrupt_depth > ORBI_CPU_LOCAL_MAX_INTERRUPT_DEPTH ||
        cpu->reserved[0] != 0 || cpu->reserved[1] != 0) return 0;

    kernel_end = cpu->kernel_stack_base + cpu->kernel_stack_bytes;
    interrupt_end = cpu->interrupt_stack_base + cpu->interrupt_stack_bytes;
    scheduler_end = cpu->scheduler_stack_base + cpu->scheduler_stack_bytes;
    if ((cpu->kernel_stack_base < interrupt_end &&
         cpu->interrupt_stack_base < kernel_end) ||
        (cpu->kernel_stack_base < scheduler_end &&
         cpu->scheduler_stack_base < kernel_end) ||
        (cpu->interrupt_stack_base < scheduler_end &&
         cpu->scheduler_stack_base < interrupt_end) ||
        (cpu->self_address >= cpu->kernel_stack_base && cpu->self_address < kernel_end) ||
        (cpu->self_address >= cpu->interrupt_stack_base && cpu->self_address < interrupt_end) ||
        (cpu->self_address >= cpu->scheduler_stack_base && cpu->self_address < scheduler_end))
        return 0;

    if ((cpu->flags & ORBI_CPU_LOCAL_ONLINE) != 0) {
        if (cpu->current_thread == 0 || cpu->online_generation == 0) return 0;
    } else if (cpu->current_thread != 0 || cpu->online_generation != 0 ||
               (cpu->flags & ORBI_CPU_LOCAL_IDLE) != 0) {
        return 0;
    }
    return 1;
}

_Static_assert(sizeof(orbi_cpu_local_v1) == ORBI_CPU_LOCAL_BYTES,
               "per-CPU local ABI v1 size");

#endif
