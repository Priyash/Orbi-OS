#ifndef ORBI_COMMON_KERNEL_ARCH_H
#define ORBI_COMMON_KERNEL_ARCH_H

#include <stddef.h>
#include <stdint.h>

#define ORBI_ARCH_ABI_VERSION 1U
#define ORBI_ARCH_MAX_CPUS 256U
#define ORBI_ARCH_MAX_INTERRUPTS 1024U

#define ORBI_ARCH_MACHINE_X86_64 0x003eU
#define ORBI_ARCH_MACHINE_AARCH64 0xaa64U
#define ORBI_ARCH_MACHINE_RISCV64 0x00f3U

#define ORBI_ARCH_FEATURE_TIMER       (1ULL << 0)
#define ORBI_ARCH_FEATURE_INTERRUPTS  (1ULL << 1)
#define ORBI_ARCH_FEATURE_SMP         (1ULL << 2)
#define ORBI_ARCH_FEATURE_CACHE_MAINT (1ULL << 3)
#define ORBI_ARCH_FEATURE_KNOWN       (ORBI_ARCH_FEATURE_TIMER | ORBI_ARCH_FEATURE_INTERRUPTS | \
                                       ORBI_ARCH_FEATURE_SMP | ORBI_ARCH_FEATURE_CACHE_MAINT)

enum orbi_arch_memory_kind {
    ORBI_ARCH_MEMORY_RAM = 1U,
    ORBI_ARCH_MEMORY_RESERVED = 2U,
    ORBI_ARCH_MEMORY_MMIO = 3U,
    ORBI_ARCH_MEMORY_FIRMWARE = 4U,
    ORBI_ARCH_MEMORY_LOADER = 5U,
    ORBI_ARCH_MEMORY_KERNEL = 6U,
    ORBI_ARCH_MEMORY_FRAMEBUFFER = 7U
};

#define ORBI_ARCH_MEMORY_READ       (1U << 0)
#define ORBI_ARCH_MEMORY_WRITE      (1U << 1)
#define ORBI_ARCH_MEMORY_EXECUTE    (1U << 2)
#define ORBI_ARCH_MEMORY_DEVICE     (1U << 3)
#define ORBI_ARCH_MEMORY_CACHEABLE  (1U << 4)
#define ORBI_ARCH_MEMORY_SECURE     (1U << 5)
#define ORBI_ARCH_MEMORY_ATTR_KNOWN ((1U << 6) - 1U)

typedef struct {
    uint64_t base;
    uint64_t bytes;
    uint32_t kind;
    uint32_t attributes;
} orbi_arch_memory_region;

typedef struct {
    uint32_t version;
    uint32_t size;
    uint32_t machine;
    uint32_t page_bytes;
    uint64_t features;
    uint64_t physical_address_limit;
    uint64_t virtual_address_limit;
    uint64_t counter_frequency_hz;
    uint32_t cache_line_bytes;
    uint32_t max_cpus;
    uint32_t max_interrupts;
    uint32_t reserved;
} orbi_arch_info;

typedef struct {
    uint32_t version;
    uint32_t size;
    void *context;
    int (*read_counter)(void *context, uint64_t *ticks);
    int (*read_counter_frequency)(void *context, uint64_t *frequency_hz);
    int (*timer_set_deadline)(void *context, uint64_t absolute_ticks);
    int (*interrupt_controller_init)(void *context, const void *firmware_table,
                                     size_t firmware_table_bytes);
    int (*irq_mask)(void *context, uint32_t irq);
    int (*irq_unmask)(void *context, uint32_t irq);
    int (*irq_acknowledge)(void *context, uint32_t irq);
    int (*irq_end)(void *context, uint32_t irq);
    int (*cpu_start)(void *context, uint32_t cpu, uint64_t entry,
                     uint64_t stack, uint64_t argument);
    int (*cpu_local_set)(void *context, uint64_t cpu_local_address);
    int (*cpu_local_get)(void *context, uint64_t *cpu_local_address);
    int (*context_switch)(void *context, void *outgoing, const void *incoming);
    void (*cache_clean)(void *context, uint64_t address, uint64_t bytes);
    void (*cache_invalidate)(void *context, uint64_t address, uint64_t bytes);
    void (*cache_sync_instruction)(void *context, uint64_t address, uint64_t bytes);
} orbi_arch_ops;

static inline int orbi_arch_is_power_of_two_u64(uint64_t value) {
    return value != 0 && (value & (value - 1U)) == 0;
}

static inline int orbi_arch_info_validate(const orbi_arch_info *info) {
    const uint32_t machine_ok =
        info && (info->machine == ORBI_ARCH_MACHINE_X86_64 ||
                 info->machine == ORBI_ARCH_MACHINE_AARCH64 ||
                 info->machine == ORBI_ARCH_MACHINE_RISCV64);
    if (!machine_ok || info->version != ORBI_ARCH_ABI_VERSION ||
        info->size != sizeof(*info) || info->page_bytes != 4096U ||
        (info->features & (ORBI_ARCH_FEATURE_TIMER | ORBI_ARCH_FEATURE_INTERRUPTS |
                           ORBI_ARCH_FEATURE_CACHE_MAINT)) !=
            (ORBI_ARCH_FEATURE_TIMER | ORBI_ARCH_FEATURE_INTERRUPTS |
             ORBI_ARCH_FEATURE_CACHE_MAINT) ||
        (info->features & ~ORBI_ARCH_FEATURE_KNOWN) != 0 ||
        info->physical_address_limit < (1ULL << 32) ||
        !orbi_arch_is_power_of_two_u64(info->physical_address_limit) ||
        info->physical_address_limit > (1ULL << 52) ||
        info->virtual_address_limit < (1ULL << 32) ||
        !orbi_arch_is_power_of_two_u64(info->virtual_address_limit) ||
        info->counter_frequency_hz == 0 ||
        !orbi_arch_is_power_of_two_u64(info->cache_line_bytes) ||
        info->cache_line_bytes < 16U || info->cache_line_bytes > 2048U ||
        info->max_cpus == 0 || info->max_cpus > ORBI_ARCH_MAX_CPUS ||
        info->max_interrupts == 0 || info->max_interrupts > ORBI_ARCH_MAX_INTERRUPTS ||
        info->reserved != 0) return 0;
    return 1;
}

static inline int orbi_arch_memory_region_validate(const orbi_arch_memory_region *region,
                                                   const orbi_arch_info *info) {
    if (!orbi_arch_info_validate(info) || !region || region->bytes == 0 ||
        region->base >= info->physical_address_limit ||
        region->bytes > info->physical_address_limit - region->base ||
        region->kind < ORBI_ARCH_MEMORY_RAM || region->kind > ORBI_ARCH_MEMORY_FRAMEBUFFER ||
        (region->attributes & ~ORBI_ARCH_MEMORY_ATTR_KNOWN) != 0 ||
        (region->attributes & (ORBI_ARCH_MEMORY_WRITE | ORBI_ARCH_MEMORY_EXECUTE)) ==
            (ORBI_ARCH_MEMORY_WRITE | ORBI_ARCH_MEMORY_EXECUTE) ||
        ((region->attributes & ORBI_ARCH_MEMORY_DEVICE) != 0 &&
         (region->attributes & ORBI_ARCH_MEMORY_EXECUTE) != 0) ||
        (region->kind == ORBI_ARCH_MEMORY_MMIO &&
         (region->attributes & ORBI_ARCH_MEMORY_DEVICE) == 0)) return 0;
    return 1;
}

static inline int orbi_arch_ops_validate(const orbi_arch_info *info,
                                         const orbi_arch_ops *ops) {
    if (!orbi_arch_info_validate(info) || !ops ||
        ops->version != ORBI_ARCH_ABI_VERSION || ops->size != sizeof(*ops) ||
        !ops->read_counter || !ops->read_counter_frequency ||
        !ops->timer_set_deadline || !ops->interrupt_controller_init ||
        !ops->irq_mask || !ops->irq_unmask || !ops->irq_acknowledge ||
        !ops->irq_end || !ops->cpu_local_set || !ops->cpu_local_get ||
        !ops->context_switch || !ops->cache_clean ||
        !ops->cache_invalidate || !ops->cache_sync_instruction) return 0;
    if ((info->features & ORBI_ARCH_FEATURE_SMP) != 0 && !ops->cpu_start)
        return 0;
    return 1;
}

_Static_assert(sizeof(orbi_arch_memory_region) == 24U,
               "architecture-neutral memory-region ABI");
_Static_assert(sizeof(orbi_arch_info) == 64U,
               "architecture capability ABI v1");

#endif
