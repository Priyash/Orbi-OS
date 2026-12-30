/*
 * Guarded AArch64 EL1 stage-1 translation activation.
 *
 * AAPCS64 arguments:
 *   x0 TTBR0_EL1 physical root table (4KB aligned, below 48-bit PA limit)
 *   x1 MAIR_EL1 value
 *   x2 TCR_EL1 value
 *   x3 SCTLR_EL1 bits to set
 *   x4 SCTLR_EL1 bits to clear
 *
 * This routine does not build tables or establish mappings. The caller must
 * ensure the new tables map this code, the active stack, return address and
 * all live data at unchanged virtual addresses before calling it.
 */
    .text
    .p2align  4
    .global orbi_aarch64_mmu_activate_el1
    .type orbi_aarch64_mmu_activate_el1, %function

orbi_aarch64_mmu_activate_el1:
    mrs     x5, CurrentEL
    cmp     x5, #4
    b.ne    .Lmmu_fail

    tst     x0, #0xfff
    b.ne    .Lmmu_fail
    lsr     x5, x0, #48
    cbnz    x5, .Lmmu_fail

    and     x5, x3, x4
    cbnz    x5, .Lmmu_fail

    /* Publish page-table writes before changing the translation regime. */
    dsb     ishst
    msr     mair_el1, x1
    msr     tcr_el1, x2
    msr     ttbr0_el1, x0
    dsb     sy
    isb

    /* Invalidate EL1/EL0 translations across the inner-shareable domain. */
    tlbi    vmalle1is
    dsb     ish
    isb

    mrs     x5, sctlr_el1
    bic     x5, x5, x4
    orr     x5, x5, x3
    msr     sctlr_el1, x5
    dsb     sy
    isb

    mov     x0, #1
    ret

.Lmmu_fail:
    mov     x0, #0
    ret

    .size orbi_aarch64_mmu_activate_el1, .-orbi_aarch64_mmu_activate_el1
