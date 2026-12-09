# DEVKIT-MPC5748G z4b secondary startup stub.
#
# @relation(LLR-PORT-002-01)
# @relation(LLR-PORT-002-02)
# @relation(LLR-PORT-002-03)
# @relation(SRS-PORT-002)
#
# Assembled with powerpc-unknown-eabi-clang -mcpu=e200z4251n3 -mvle
# (scaffolding fallback; desired e200z4204n3 BLOCKED — see assumptions).
# Entry is reached only after a verified MC_ME release from z4a.
# That release sequence is BLOCKED until manuals listed in
# targets/mpc5748g-assumptions.md are available.
# This image is e200z4-class only; do not migrate tasks to z2.

	.section .text, "ax"
	.globl _oxide_boot_z4b
	.type _oxide_boot_z4b, @function
_oxide_boot_z4b:
	e_lis 1, __stack_top@h
	e_or2i 1, __stack_top@l
	se_li 0, 0
	e_stwu 1, -16(1)
	e_stw 0, 0(1)

	e_lis 3, __bss_start@h
	e_or2i 3, __bss_start@l
	e_lis 4, __bss_end@h
	e_or2i 4, __bss_end@l
	se_li 5, 0
1:
	se_cmpl 3, 4
	e_bge 2f
	e_stw 5, 0(3)
	e_addi 3, 3, 4
	e_b 1b
2:
	e_lis 3, __data_start@h
	e_or2i 3, __data_start@l
	e_lis 4, __data_end@h
	e_or2i 4, __data_end@l
	e_lis 5, __data_load@h
	e_or2i 5, __data_load@l
3:
	se_cmpl 3, 4
	e_bge 4f
	e_lwz 6, 0(5)
	e_stw 6, 0(3)
	e_addi 3, 3, 4
	e_addi 5, 5, 4
	e_b 3b
4:
	# Shared handshake ASSUMPTION: marker at 0x40090004.
	e_lis 3, 0x4009
	e_lis 4, 0
	e_or2i 4, 0x5A42
	e_stw 4, 4(3)
5:
	se_nop
	e_b 5b
	.size _oxide_boot_z4b, . - _oxide_boot_z4b
