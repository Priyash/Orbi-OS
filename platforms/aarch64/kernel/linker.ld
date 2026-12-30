ENTRY(_start)
SECTIONS
{
  . = 0x40080000;
  /* Keep the exception table out of the broad .text.* wildcard below.
   * Otherwise LLD consumes .text.vectors before the dedicated output
   * section can collect it, leaving the kernel without a VBAR target.
   */
  .text : ALIGN(4096) { KEEP(*(.text.entry)) *(.text .text.[!v]* .text.v[!e]*) }
  .vectors : ALIGN(2048) { KEEP(*(.text.vectors)) }
  .rodata : ALIGN(4096) { *(.rodata .rodata.*) }
  .data : ALIGN(4096) { *(.data .data.*) }
  .bss (NOLOAD) : ALIGN(4096) { *(.bss .bss.*) *(COMMON) }
  /DISCARD/ : { *(.comment) *(.note*) *(.eh_frame*) }
}
