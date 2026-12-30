/* AArch64 EL1 vector table: sixteen 128-byte slots, 2 KiB aligned.
 * Every exception is masked and routed to a fail-stop diagnostic handler.
 * Recovery is deliberately not attempted before per-vector state is saved.
 */
.section .text.vectors,"ax"
.balign 2048
.global orbi_aarch64_vectors
.type orbi_aarch64_vectors,%function
orbi_aarch64_vectors:
.macro VECTOR slot
    mov x0, #\slot
    b orbi_aarch64_exception_dispatch
    .space 120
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
.size orbi_aarch64_vectors, .-orbi_aarch64_vectors
