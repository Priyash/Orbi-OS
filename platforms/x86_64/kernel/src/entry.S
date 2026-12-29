/* Minimal freestanding kernel entry for Orbi Milestone 5.1.
 * Loader ABI: RDI = pointer to 120-byte ORBIHOF1 v1 handoff,
 * RSI = handoff byte length, RSP = 16-byte aligned dedicated kernel stack.
 * No firmware services are available here. This stub validates the fixed
 * header before emitting a serial marker; it is not a scheduler or OS yet.
 */
.section .text.entry,"ax",@progbits
.global _start
.type _start,@function
.code64
_start:
    cli
    cld

    testq %rdi, %rdi
    jz .Lhalt
    cmpq $120, %rsi
    jb .Lhalt
    /* "ORBIHOF1" as a little-endian u64. */
    movabsq $0x31464f484942524f, %rax
    cmpq %rax, 0(%rdi)
    jne .Lhalt
    cmpw $1, 8(%rdi)
    jne .Lhalt
    cmpw $120, 10(%rdi)
    jne .Lhalt
    cmpl $0x8664, 12(%rdi)
    jne .Lhalt
    testq $15, %rsp
    jne .Lhalt

    /* Initialize COM1 for 115200 8N1. */
    movw $0x3f9, %dx
    xorb %al, %al
    outb %al, %dx
    movw $0x3fb, %dx
    movb $0x80, %al
    outb %al, %dx
    movw $0x3f8, %dx
    movb $1, %al
    outb %al, %dx
    movw $0x3f9, %dx
    xorb %al, %al
    outb %al, %dx
    movw $0x3fb, %dx
    movb $3, %al
    outb %al, %dx
    movw $0x3fa, %dx
    movb $0xc7, %al
    outb %al, %dx
    movw $0x3fc, %dx
    movb $0x0b, %al
    outb %al, %dx

    leaq .Lkernel_marker(%rip), %rsi
.Lwrite:
    movb (%rsi), %al
    testb %al, %al
    jz .Lhalt
.Lwait_uart:
    movw $0x3fd, %dx
    inb %dx, %al
    testb $0x20, %al
    jz .Lwait_uart
    movb (%rsi), %al
    movw $0x3f8, %dx
    outb %al, %dx
    incq %rsi
    jmp .Lwrite

.Lhalt:
    cli
.Lhalt_loop:
    hlt
    jmp .Lhalt_loop

.section .rodata,"a",@progbits
.Lkernel_marker:
    .asciz "ORBI_NATIVE_KERNEL_ENTRY_V1\r\n"

.section .note.GNU-stack,"",@progbits
