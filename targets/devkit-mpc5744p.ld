/* Link the qualified library for the DEVKIT-MPC5744P.
 * @relation(SRS-RES-003)
 *
 * Code flash and SRAM addresses are the MPC5744P map: 2 MB at 0x01000000
 * and 384 KB at 0x40000000. The boot section is the BAM reset record at
 * boot location 4. __stack_top is the byte after SRAM.
 */
MEMORY {
  flash : ORIGIN = 0x01000000, LENGTH = 0x00200000
  sram  : ORIGIN = 0x40000000, LENGTH = 0x00060000
}
ENTRY(_oxide_boot)
__stack_top = 0x40060000;
SECTIONS {
  .boot : { KEEP(*(.boot)) } > flash
  .ivpr ALIGN(256) : { KEEP(*(.ivpr)) } > flash
  .text : { *(.text*) } > flash
  .rodata : { *(.rodata*) } > flash
  .data : {
    . = ALIGN(4);
    __data_start = .;
    *(.data*)
    . = ALIGN(4);
    __data_end = .;
  } > sram AT> flash
  __data_load = LOADADDR(.data);
  .bss : {
    . = ALIGN(4);
    __bss_start = .;
    *(.bss*)
    *(COMMON)
    . = ALIGN(4);
    __bss_end = .;
  } > sram
  /DISCARD/ : { *(.note.GNU-stack) *(.comment) *(.eh_frame) }
}
