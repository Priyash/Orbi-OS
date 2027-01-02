#ifndef ORBI_AARCH64_GICV3_H
#define ORBI_AARCH64_GICV3_H
#include <stdint.h>

#define ORBI_GICV3_INTID_SPURIOUS_MIN 1020U
#define ORBI_GICV3_PPI_PHYSICAL_TIMER 30U
#define ORBI_GICV3_POLL_LIMIT 100000U
#define ORBI_GICV3_REDIST_SGI_BASE 0x10000ULL

typedef enum {
    ORBI_GICV3_SYSREG_SRE_EL1 = 1,
    ORBI_GICV3_SYSREG_PMR_EL1,
    ORBI_GICV3_SYSREG_BPR1_EL1,
    ORBI_GICV3_SYSREG_IGRPEN1_EL1,
    ORBI_GICV3_SYSREG_IAR1_EL1,
    ORBI_GICV3_SYSREG_EOIR1_EL1
} orbi_gicv3_sysreg;

typedef struct {
    uint32_t (*read32)(void *context, uint64_t address);
    void (*write32)(void *context, uint64_t address, uint32_t value);
    uint64_t (*read_sysreg)(void *context, orbi_gicv3_sysreg reg);
    void (*write_sysreg)(void *context, orbi_gicv3_sysreg reg, uint64_t value);
    void (*barrier)(void *context);
    void *context;
} orbi_gicv3_ops;

typedef struct {
    orbi_gicv3_ops ops;
    uint64_t distributor_base;
    uint64_t redistributor_base;
    uint64_t redistributor_sgi_base;
    uint32_t implemented_interrupts;
    uint8_t initialized;
} orbi_gicv3;

int orbi_gicv3_native_ops(orbi_gicv3_ops *ops);
int orbi_gicv3_init(orbi_gicv3 *gic, const orbi_gicv3_ops *ops,
                    uint64_t distributor_base, uint64_t redistributor_base);
int orbi_gicv3_enable_ppi(orbi_gicv3 *gic, uint32_t intid, uint8_t priority);
uint32_t orbi_gicv3_acknowledge(orbi_gicv3 *gic);
int orbi_gicv3_end(orbi_gicv3 *gic, uint32_t acknowledge_value);
#endif
