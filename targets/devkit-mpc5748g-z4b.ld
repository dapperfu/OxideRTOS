/* DEVKIT-MPC5748G z4b (secondary e200z4) link map.
 * @relation(LLR-PORT-002-01)
 * @relation(LLR-PORT-002-02)
 * @relation(SRS-PORT-002)
 *
 * ASSUMPTION (verify against NXP MPC5748G Reference Manual):
 *   z4b flash image lives at 0x01100000 (1 MiB), separate from z4a.
 *   Private SRAM is 192 KiB at 0x40030000.
 * Secondary-core release into this ENTRY is BLOCKED pending MC_ME details
 * in targets/mpc5748g-assumptions.md.
 */
MEMORY {
  flash : ORIGIN = 0x01100000, LENGTH = 0x00100000
  sram  : ORIGIN = 0x40030000, LENGTH = 0x00030000
}
ENTRY(_oxide_boot_z4b)
__stack_top = 0x40060000;
SECTIONS {
  .text : { KEEP(*(.text*)) } > flash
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
