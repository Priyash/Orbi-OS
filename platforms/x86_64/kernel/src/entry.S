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
    cmpq $152, %rsi
    jb .Lhalt
    testq $7, %rdi
    jne .Lhalt
    /* "ORBIHOF1" as a little-endian u64. */
    movabsq $0x31464f484942524f, %rax
    cmpq %rax, 0(%rdi)
    jne .Lhalt
    cmpw $1, 8(%rdi)
    jne .Lhalt
    cmpw $152, 10(%rdi)
    jne .Lhalt
    cmpl $0x8664, 12(%rdi)
    jne .Lhalt
    cmpq $0, 16(%rdi)
    je .Lhalt
    cmpl $1, 24(%rdi)
    jne .Lhalt
    cmpl $40, 28(%rdi)
    jb .Lhalt
    cmpl $4096, 28(%rdi)
    ja .Lhalt
    cmpq $0, 32(%rdi)
    je .Lhalt
    cmpq $0, 40(%rdi)
    je .Lhalt
    movq 40(%rdi), %rax
    cmpq $0x20000000, %rax
    ja .Lhalt
    movabsq $0x000fffffffffffff, %rdx
    cmpq %rdx, 32(%rdi)
    ja .Lhalt
    movq 32(%rdi), %rax
    movq 40(%rdi), %rcx
    decq %rcx
    addq %rcx, %rax
    jc .Lhalt
    cmpq %rdx, %rax
    ja .Lhalt
    addq $1, %rax
    movq 48(%rdi), %rcx
    cmpq 32(%rdi), %rcx
    jb .Lhalt
    cmpq %rax, %rcx
    jae .Lhalt
    cmpl $1, 112(%rdi)
    jb .Lhalt
    cmpl $256, 112(%rdi)
    ja .Lhalt
    movq 104(%rdi), %rax
    movabsq $0x000fffffffffffff, %rdx
    cmpq %rdx, %rax
    ja .Lhalt
    /* Framebuffer base and size must either both be zero or both be set. */
    movq 88(%rdi), %rax
    movq 96(%rdi), %rcx
    testq %rax, %rax
    jz .Lno_framebuffer
    testq %rcx, %rcx
    jz .Lhalt
    addq %rcx, %rax
    jc .Lhalt
    movabsq $0x000fffffffffffff, %rdx
    cmpq %rdx, %rax
    ja .Lhalt
    jmp .Lframebuffer_checked
.Lno_framebuffer:
    testq %rcx, %rcx
    jnz .Lhalt
.Lframebuffer_checked:
    testq $15, %rsp
    jne .Lhalt
    /* ABI v2 appends the validated firmware memory-map and stack ranges. */
    cmpq $0, 120(%rdi)
    je .Lhalt
    testq $7, 120(%rdi)
    jne .Lhalt
    cmpq $0, 128(%rdi)
    je .Lhalt
    cmpq $0, 136(%rdi)
    je .Lhalt
    cmpq $0, 144(%rdi)
    je .Lhalt
    /* C validator checks every descriptor, the map's own LoaderData ownership,
       the handoff and complete stack ranges, and executable entry provenance. */
    movq %rdi, %rbx
    movq %rsp, %rsi
    call orbi_validate_handoff_memory_map
    testl %eax, %eax
    jz .Lhalt
    movq %rbx, %rdi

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
