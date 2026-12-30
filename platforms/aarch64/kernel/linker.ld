ENTRY(_start)
SECTIONS
{
  . = 0x40080000;
  .text : ALIGN(4096) { KEEP(*(.text.entry)) *(.text .text.*) }
  .vectors : ALIGN(2048) { KEEP(*(.text.vectors)) }
  .rodata : ALIGN(4096) { *(.rodata .rodata.*) }
  .data : ALIGN(4096) { *(.data .data.*) }
  .bss (NOLOAD) : ALIGN(4096) { *(.bss .bss.*) *(COMMON) }
  /DISCARD/ : { *(.comment) *(.note*) *(.eh_frame*) }
}
