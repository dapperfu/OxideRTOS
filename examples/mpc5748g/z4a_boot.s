# DEVKIT-MPC5748G z4a boot stub (bring-up scaffolding).
#
# @relation(LLR-PORT-002-01)
# @relation(LLR-PORT-002-03)
# @relation(SRS-PORT-002)
#
# Assembled with powerpc-unknown-eabi-clang -mcpu=e200z4251n3 -mvle
# (scaffolding fallback; desired e200z4204n3 BLOCKED — see assumptions).
# BAM half-word 0x015A0000 mirrors the MPC5744P pattern as an ASSUMPTION;
# confirm against the NXP MPC5748G Reference Manual (BLOCKED if absent).
# Secondary-core release is not performed here; see
# targets/mpc5748g-assumptions.md.

	.section .boot, "a"
	.long 0x015A0000
	.long _oxide_boot_z4a

	.section .text, "ax"
	.globl _oxide_boot_z4a
	.type _oxide_boot_z4a, @function
_oxide_boot_z4a:
	e_lis 1, __stack_top@h
	e_or2i 1, __stack_top@l
	se_li 0, 0
	e_stwu 1, -16(1)
	e_stw 0, 0(1)

	# Clear BSS.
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
	# Copy .data from flash load address.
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
	# Park: full RTOS start and MC_ME secondary release remain scaffolding.
	# Handshake marker at shared base ASSUMPTION 0x40090000.
	e_lis 3, 0x4009
	e_lis 4, 0
	e_or2i 4, 0x5A41
	e_stw 4, 0(3)
5:
	se_nop
	e_b 5b
	.size _oxide_boot_z4a, . - _oxide_boot_z4a
