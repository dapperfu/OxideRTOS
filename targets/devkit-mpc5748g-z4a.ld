/* DEVKIT-MPC5748G z4a (boot core) link map.
 * @relation(LLR-PORT-002-01)
 * @relation(SRS-PORT-002)
 *
 * ASSUMPTION (verify against NXP MPC5748G Reference Manual):
 *   Application flash window starts at 0x01000000.
 *   z4a owns the first 1 MiB of that window and is the BAM boot core.
 *   Private SRAM is a 192 KiB slice at 0x40000000 of a 768 KiB system RAM.
 * Exact BAM reset-configuration half-word and flash base remain BLOCKED until
 * the named manuals in targets/mpc5748g-assumptions.md are available.
 */
MEMORY {
  flash : ORIGIN = 0x01000000, LENGTH = 0x00100000
  sram  : ORIGIN = 0x40000000, LENGTH = 0x00030000
}
ENTRY(_oxide_boot_z4a)
__stack_top = 0x40030000;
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
