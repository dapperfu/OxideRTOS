/* DEVKIT-MPC5744P: 2 MB code flash at 0x01000000, 384 KB SRAM at 0x40000000. */
MEMORY {
  flash : ORIGIN = 0x01000000, LENGTH = 0x00200000
  sram  : ORIGIN = 0x40000000, LENGTH = 0x00060000
}
ENTRY(_reset)
__stack_top = 0x40060000;
SECTIONS {
  .boot : { KEEP(*(.boot)) } > flash
  .text : { *(.text*) } > flash
  .rodata : { *(.rodata*) } > flash
  .data : { . = ALIGN(4); __data_start = .; *(.data*) *(.sdata*) . = ALIGN(4); __data_end = .; } > sram AT> flash
  __data_load = LOADADDR(.data);
  .bss : { . = ALIGN(4); __bss_start = .; *(.bss*) *(.sbss*) *(COMMON) . = ALIGN(4); __bss_end = .; } > sram
  /DISCARD/ : { *(.note.GNU-stack) *(.comment) *(.eh_frame) }
}
