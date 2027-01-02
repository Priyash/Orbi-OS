/* AArch64 EL1 vector table: sixteen 128-byte slots, 2 KiB aligned.
 * Each slot preserves interrupted x0 before tagging the vector. The common
 * entry saves x1-x30 and passes a 256-byte aligned register frame to C.
 * Dispatch is fail-stop; recovery is not yet enabled.
 */
.section .text.vectors,"ax"
.balign 2048
.global orbi_aarch64_vectors
.type orbi_aarch64_vectors,%function
orbi_aarch64_vectors:
.macro VECTOR slot
    str x0, [sp, #-16]!
    mov x0, #\slot
    b .Lexception_common
    .space 112
.endm
    VECTOR 0
    VECTOR 1
    VECTOR 2
    VECTOR 3
    VECTOR 4
    VECTOR 5
    VECTOR 6
    VECTOR 7
    VECTOR 8
    VECTOR 9
    VECTOR 10
    VECTOR 11
    VECTOR 12
    VECTOR 13
    VECTOR 14
    VECTOR 15
.Lexception_common:
    sub sp, sp, #256
    stp x1,  x2,  [sp, #8]
    stp x3,  x4,  [sp, #24]
    stp x5,  x6,  [sp, #40]
    stp x7,  x8,  [sp, #56]
    stp x9,  x10, [sp, #72]
    stp x11, x12, [sp, #88]
    stp x13, x14, [sp, #104]
    stp x15, x16, [sp, #120]
    stp x17, x18, [sp, #136]
    stp x19, x20, [sp, #152]
    stp x21, x22, [sp, #168]
    stp x23, x24, [sp, #184]
    stp x25, x26, [sp, #200]
    stp x27, x28, [sp, #216]
    stp x29, x30, [sp, #232]
    ldr x9, [sp, #256]
    str x9, [sp]
    add sp, sp, #16
    sub sp, sp, #16
    mov x1, sp
    bl orbi_aarch64_exception_dispatch
    b .
.size orbi_aarch64_vectors, .-orbi_aarch64_vectors
