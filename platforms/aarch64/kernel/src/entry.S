/* AArch64 kernel entry contract v2.
 * x0 = pointer to ORBIAR64 handoff, x1 = exact handoff bytes.
 * Firmware/loader must enter at EL1 with a 16-byte aligned, mapped stack.
 * This remains a validation/bootstrap entry, not yet a complete boot path.
 */
.section .text.entry,"ax"
.global _start
.type _start,%function
_start:
    msr daifset, #0xf
    /* Do not execute EL1 system-register setup from EL2/EL3. The loader
       currently promises an EL1 entry; reject every other exception level. */
    mrs x9, CurrentEL
    cmp x9, #4
    b.ne .Lhalt
    /* Check the ABI stack invariant before the first C call (and its prologue). */
    mov x9, sp
    tst x9, #15
    b.ne .Lhalt
    mov x19, x0
    mov x20, x1
    mov x2, sp
    mov x0, x19
    mov x1, x20
    bl orbi_aarch64_validate_handoff
    cbz w0, .Lhalt
    bl orbi_aarch64_install_vectors
.Lhalt:
    msr daifset, #0xf
1:  wfe
    b 1b
.size _start, .-_start
