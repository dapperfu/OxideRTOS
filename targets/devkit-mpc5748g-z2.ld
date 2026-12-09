/* DEVKIT-MPC5748G z2 (e200z2 AMP) link map.
 * @relation(LLR-PORT-002-01)
 * @relation(LLR-PORT-002-02)
 * @relation(SRS-PORT-002)
 *
 * ASSUMPTION (verify against NXP MPC5748G Reference Manual):
 *   z2 flash image lives at 0x01200000 (1 MiB).
 *   Private SRAM is 192 KiB at 0x40060000.
 * This image must not share a ready list or migrate tasks with z4 images.
 * Secondary-core release into this ENTRY is BLOCKED pending MC_ME details
 * in targets/mpc5748g-assumptions.md.
 */
MEMORY {
  flash : ORIGIN = 0x01200000, LENGTH = 0x00100000
  sram  : ORIGIN = 0x40060000, LENGTH = 0x00030000
}
ENTRY(_oxide_boot_z2)
__stack_top = 0x40090000;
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
