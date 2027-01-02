#include "gicv3.h"

#define GICD_CTLR 0x0000ULL
#define GICD_TYPER 0x0004ULL
#define GICD_CTLR_ENABLE_G1NS (1U << 1)
#define GICD_CTLR_ARE_NS (1U << 4)
#define GICD_CTLR_RWP (1U << 31)
#define GICR_CTLR 0x0000ULL
#define GICR_WAKER 0x0014ULL
#define GICR_WAKER_PROCESSOR_SLEEP (1U << 1)
#define GICR_WAKER_CHILDREN_ASLEEP (1U << 2)
#define GICR_CTLR_RWP (1U << 3)
#define GICR_IGROUPR0 0x00080ULL
#define GICR_ISENABLER0 0x00100ULL
#define GICR_IPRIORITYR 0x00400ULL

static int wait_clear(const orbi_gicv3_ops *ops, uint64_t address,
                      uint32_t mask) {
    uint32_t i;
    for (i = 0; i < ORBI_GICV3_POLL_LIMIT; ++i)
        if ((ops->read32(ops->context, address) & mask) == 0U) return 1;
    return 0;
}

int orbi_gicv3_init(orbi_gicv3 *gic, const orbi_gicv3_ops *ops,
                    uint64_t distributor_base, uint64_t redistributor_base) {
    uint32_t typer, waker, lines;
    uint64_t sgi_base;
    if (!gic) return 0;
    gic->initialized = 0;
    if (!ops || !ops->read32 || !ops->write32 || !ops->read_sysreg ||
        !ops->write_sysreg || !ops->barrier || distributor_base == 0 ||
        redistributor_base == 0 || (distributor_base & 0xfffU) != 0 ||
        (redistributor_base & 0xffffU) != 0) return 0;

    gic->ops = *ops;
    gic->distributor_base = distributor_base;
    gic->redistributor_base = redistributor_base;
    gic->redistributor_sgi_base = 0;
    gic->implemented_interrupts = 0;

    /* Disable the non-secure distributor group while changing its routing mode. */
    ops->write32(ops->context, distributor_base + GICD_CTLR, 0);
    ops->barrier(ops->context);
    if (!wait_clear(ops, distributor_base + GICD_CTLR, GICD_CTLR_RWP))
        return 0;
    typer = ops->read32(ops->context, distributor_base + GICD_TYPER);
    lines = ((typer & 0x1fU) + 1U) * 32U;
    if (lines < 32U || lines > 1024U) return 0;

    /* Wake the boot CPU's redistributor before touching its SGI/PPI frame. */
    waker = ops->read32(ops->context, redistributor_base + GICR_WAKER);
    waker &= ~GICR_WAKER_PROCESSOR_SLEEP;
    ops->write32(ops->context, redistributor_base + GICR_WAKER, waker);
    ops->barrier(ops->context);
    {
        uint32_t i;
        for (i = 0; i < ORBI_GICV3_POLL_LIMIT; ++i) {
            waker = ops->read32(ops->context, redistributor_base + GICR_WAKER);
            if ((waker & GICR_WAKER_CHILDREN_ASLEEP) == 0U) break;
        }
        if (i == ORBI_GICV3_POLL_LIMIT) return 0;
    }

    /* Enable affinity routing and Group 1 non-secure delivery. */
    ops->write32(ops->context, distributor_base + GICD_CTLR,
                 GICD_CTLR_ARE_NS | GICD_CTLR_ENABLE_G1NS);
    ops->barrier(ops->context);
    if (!wait_clear(ops, distributor_base + GICD_CTLR, GICD_CTLR_RWP))
        return 0;

    sgi_base = redistributor_base + ORBI_GICV3_REDIST_SGI_BASE;
    gic->redistributor_sgi_base = sgi_base;
    ops->write_sysreg(ops->context, ORBI_GICV3_SYSREG_SRE_EL1, 1U);
    ops->barrier(ops->context);
    if ((ops->read_sysreg(ops->context, ORBI_GICV3_SYSREG_SRE_EL1) & 1U) == 0U)
        return 0;
    ops->write_sysreg(ops->context, ORBI_GICV3_SYSREG_PMR_EL1, 0xffU);
    ops->write_sysreg(ops->context, ORBI_GICV3_SYSREG_BPR1_EL1, 0U);
    ops->write_sysreg(ops->context, ORBI_GICV3_SYSREG_IGRPEN1_EL1, 1U);
    ops->barrier(ops->context);

    gic->implemented_interrupts = lines;
    gic->initialized = 1;
    return 1;
}

int orbi_gicv3_enable_ppi(orbi_gicv3 *gic, uint32_t intid, uint8_t priority) {
    uint64_t address;
    uint32_t bit;
    if (!gic || !gic->initialized || intid < 16U || intid >= 32U)
        return 0;
    bit = 1U << intid;
    address = gic->redistributor_sgi_base;
    gic->ops.write32(gic->ops.context, address + GICR_IGROUPR0,
                     gic->ops.read32(gic->ops.context, address + GICR_IGROUPR0) | bit);
    gic->ops.write32(gic->ops.context, address + GICR_IPRIORITYR + intid,
                     (uint32_t)priority);
    gic->ops.write32(gic->ops.context, address + GICR_ISENABLER0, bit);
    gic->ops.barrier(gic->ops.context);
    return 1;
}

uint32_t orbi_gicv3_acknowledge(orbi_gicv3 *gic) {
    if (!gic || !gic->initialized) return ORBI_GICV3_INTID_SPURIOUS_MIN;
    return (uint32_t)gic->ops.read_sysreg(gic->ops.context,
                                          ORBI_GICV3_SYSREG_IAR1_EL1);
}

int orbi_gicv3_end(orbi_gicv3 *gic, uint32_t intid) {
    if (!gic || !gic->initialized || intid >= ORBI_GICV3_INTID_SPURIOUS_MIN)
        return 0;
    gic->ops.write_sysreg(gic->ops.context, ORBI_GICV3_SYSREG_EOIR1_EL1, intid);
    gic->ops.barrier(gic->ops.context);
    return 1;
}
