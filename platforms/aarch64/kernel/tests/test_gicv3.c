#include "../src/gicv3.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

typedef struct {
    uint32_t ctlr, typer, waker, group, enable, priority;
    uint64_t sys[8];
    unsigned barriers;
    int hold_rwp, hold_asleep, sre_stuck;
} fake_gic;

static uint32_t read32(void *ctx, uint64_t a) {
    fake_gic *f = (fake_gic *)ctx;
    if (a == 0x08000000ULL) return f->ctlr | (f->hold_rwp ? (1U << 31) : 0U);
    if (a == 0x08000004ULL) return f->typer;
    if (a == 0x08010014ULL) return f->waker | (f->hold_asleep ? (1U << 2) : 0U);
    if (a == 0x08020080ULL) return f->group;
    if (a == 0x08020100ULL) return f->enable;
    if (a == 0x08020418ULL) return f->priority;
    return 0;
}
static void write32(void *ctx, uint64_t a, uint32_t v) {
    fake_gic *f = (fake_gic *)ctx;
    if (a == 0x08000000ULL) f->ctlr = v;
    else if (a == 0x08010014ULL) f->waker = v;
    else if (a == 0x08020080ULL) f->group = v;
    else if (a == 0x08020100ULL) f->enable |= v;
    else if (a == 0x08020418ULL) f->priority = v;
}
static uint64_t read_sys(void *ctx, orbi_gicv3_sysreg r) {
    fake_gic *f = (fake_gic *)ctx;
    return r == ORBI_GICV3_SYSREG_SRE_EL1 && f->sre_stuck ? 0 : f->sys[r];
}
static void write_sys(void *ctx, orbi_gicv3_sysreg r, uint64_t v) {
    ((fake_gic *)ctx)->sys[r] = v;
}
static void barrier(void *ctx) { ++((fake_gic *)ctx)->barriers; }

int main(void) {
    fake_gic f;
    orbi_gicv3 g;
    orbi_gicv3_ops ops = {read32, write32, read_sys, write_sys, barrier, &f};
    memset(&f, 0, sizeof(f));
    memset(&g, 0, sizeof(g));
    f.typer = 7U; /* 256 interrupt IDs */
    f.waker = 1U << 1;
    assert(orbi_gicv3_init(&g, &ops, 0x08000000ULL, 0x08010000ULL));
    assert(g.initialized && g.implemented_interrupts == 256U);
    assert((f.waker & (1U << 1)) == 0U);
    assert(f.sys[ORBI_GICV3_SYSREG_PMR_EL1] == 0xffU);
    assert(f.sys[ORBI_GICV3_SYSREG_IGRPEN1_EL1] == 1U);
    f.priority = 0x11223344U;
    assert(orbi_gicv3_enable_ppi(&g, ORBI_GICV3_PPI_PHYSICAL_TIMER, 0x80U));
    assert((f.group & (1U << ORBI_GICV3_PPI_PHYSICAL_TIMER)) != 0U);
    assert((f.enable & (1U << ORBI_GICV3_PPI_PHYSICAL_TIMER)) != 0U);
    assert(f.priority == 0x11803344U);
    assert(!orbi_gicv3_enable_ppi(&g, 32U, 0x80U));
    f.sys[ORBI_GICV3_SYSREG_IAR1_EL1] = 0x8000002aU;
    assert(orbi_gicv3_acknowledge(&g) == 0x8000002aU);
    assert(orbi_gicv3_end(&g, 0x8000002aU));
    assert(!orbi_gicv3_end(&g, 1020U));
    assert(f.sys[ORBI_GICV3_SYSREG_EOIR1_EL1] == 0x8000002aU);
    assert(f.barriers >= 3U);

    memset(&f, 0, sizeof(f));
    f.typer = 0x1fU;
    f.waker = 0;
    f.hold_rwp = 1;
    assert(!orbi_gicv3_init(&g, &ops, 0x08000000ULL, 0x08010000ULL));
    assert(!g.initialized);
    f.hold_rwp = 0;
    f.hold_asleep = 1;
    assert(!orbi_gicv3_init(&g, &ops, 0x08000000ULL, 0x08010000ULL));
    assert(!g.initialized);
    assert(!orbi_gicv3_init(&g, &ops, 0, 0x08010000ULL));
    f.hold_asleep = 0;
    f.sre_stuck = 1;
    assert(!orbi_gicv3_init(&g, &ops, 0x08000000ULL, 0x08010000ULL));
    assert(!g.initialized);
    assert(!orbi_gicv3_native_ops(NULL));
    puts("AArch64 GICv3 contract: PASS");
    return 0;
}
