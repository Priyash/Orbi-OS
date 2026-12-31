/*
 * Guarded AArch64 EL1 stage-1 translation activation.
 *
 * AAPCS64 arguments:
 *   x0 TTBR0_EL1 physical root table (4KB aligned, below the configured IPS limit)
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

    cbz     x0, .Lmmu_fail
    tst     x0, #0xfff
    b.ne    .Lmmu_fail
    lsr     x5, x0, #48
    cbnz    x5, .Lmmu_fail

    /* Accept only the exact lower-48-bit, 4KB, WBWA/inner-shareable
       translation regime produced by the kernel policy helper. */
    mov     x5, #0xff
    cmp     x1, x5
    b.ne    .Lmmu_fail
    and     x5, x2, #0x3f
    cmp     x5, #16
    b.ne    .Lmmu_fail
    ubfx    x5, x2, #8, #2
    cmp     x5, #1
    b.ne    .Lmmu_fail
    ubfx    x5, x2, #10, #2
    cmp     x5, #1
    b.ne    .Lmmu_fail
    ubfx    x5, x2, #12, #2
    cmp     x5, #3
    b.ne    .Lmmu_fail
    ubfx    x5, x2, #14, #2
    cbnz    x5, .Lmmu_fail
    tbz     x2, #7, .Lmmu_epd0_ok
    b       .Lmmu_fail
.Lmmu_epd0_ok:
    ubfx    x5, x2, #16, #6
    cmp     x5, #16
    b.ne    .Lmmu_fail
    tbz     x2, #22, .Lmmu_a1_ok
    b       .Lmmu_fail
.Lmmu_a1_ok:
    tbnz    x2, #23, .Lmmu_epd1_ok
    b       .Lmmu_fail
.Lmmu_epd1_ok:
    ubfx    x5, x2, #24, #2
    cmp     x5, #1
    b.ne    .Lmmu_fail
    ubfx    x5, x2, #26, #2
    cmp     x5, #1
    b.ne    .Lmmu_fail
    ubfx    x5, x2, #28, #2
    cmp     x5, #3
    b.ne    .Lmmu_fail
    ubfx    x5, x2, #30, #2
    cmp     x5, #2
    b.ne    .Lmmu_fail
    /* Reject every optional/extended TCR feature and every reserved
       high bit. This policy deliberately supports only the fields above. */
    lsr     x5, x2, #35
    cbnz    x5, .Lmmu_fail

    /* Validate the requested IPS against the CPU PARange and 4KB support. */
    ubfx    x6, x2, #32, #3
    cmp     x6, #5
    b.hi    .Lmmu_fail
    mrs     x5, id_aa64mmfr0_el1
    and     x7, x5, #0xf
    cmp     x7, #6
    b.hi    .Lmmu_fail
    cmp     x6, x7
    b.hi    .Lmmu_fail
    ubfx    x7, x5, #28, #4
    cbnz    x7, .Lmmu_fail
    adr     x5, .Lpa_bits
    ldrb    w7, [x5, x6]
    lsr     x5, x0, x7
    cbnz    x5, .Lmmu_fail

    and     x5, x3, x4
    cbnz    x5, .Lmmu_fail
    movz    x5, #0x101d
    movk    x5, #0x8, lsl #16
    cmp     x3, x5
    b.ne    .Lmmu_fail
    movz    x5, #0x300, lsl #16
    cmp     x4, x5
    b.ne    .Lmmu_fail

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
    .p2align 2
.Lpa_bits:
    .byte   32, 36, 40, 42, 44, 48

/* Inner-shareable EL1/EL0 stage-1 invalidation for one 4KB VA.
 * x0 is the virtual address; the operand is the VA page number. Call only
 * after the translation regime is active and the address space is shared.
 */
    .global orbi_aarch64_mmu_tlbi_va
    .type orbi_aarch64_mmu_tlbi_va, %function
orbi_aarch64_mmu_tlbi_va:
    dsb     ishst
    lsr     x0, x0, #12
    tlbi    vaae1is, x0
    dsb     ish
    isb
    ret
    .size orbi_aarch64_mmu_tlbi_va, .-orbi_aarch64_mmu_tlbi_va

/* C callback ABI: x0 is an opaque context (ignored), x1 is the VA. */
    .global orbi_aarch64_mmu_tlbi_callback
    .type orbi_aarch64_mmu_tlbi_callback, %function
orbi_aarch64_mmu_tlbi_callback:
    dsb     ishst
    lsr     x1, x1, #12
    tlbi    vaae1is, x1
    dsb     ish
    isb
    ret
    .size orbi_aarch64_mmu_tlbi_callback, .-orbi_aarch64_mmu_tlbi_callback

    .global orbi_aarch64_mmu_get_hardware_parange
    .type orbi_aarch64_mmu_get_hardware_parange, %function
orbi_aarch64_mmu_get_hardware_parange:
    mrs     x0, id_aa64mmfr0_el1
    and     x0, x0, #0xf
    ret
    .size orbi_aarch64_mmu_get_hardware_parange, .-orbi_aarch64_mmu_get_hardware_parange


