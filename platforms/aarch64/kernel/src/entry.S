/* AArch64 kernel entry contract v2.
 * x0 = pointer to ORBIAR64 handoff, x1 = exact handoff bytes.
 * The firmware/loader must enter with a 16-byte aligned, mapped stack.
 * This remains a validation/bootstrap entry, not yet a complete boot path.
 */
.section .text.entry,"ax"
.global _start
.type _start,%function
_start:
    msr daifset, #0xf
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
