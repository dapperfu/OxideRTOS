# Reset and tick entry for the DEVKIT-MPC5744P image.
#
# @relation(SRS-RES-003)
#
# Assembled with powerpc-unknown-eabi-clang -mcpu=e200z4251n3 -mvle.
# The BAM accepts the reset configuration half-word at the start of boot
# location 4 (0x01000000). External interrupts land at IVPR + 0x40, which
# is the OxideRTOS tick. Lamp periods are not programmed here.

	.section .boot, "a"
	.long 0x015A0000
	.long _oxide_boot

	.section .text, "ax"
	.globl _oxide_boot
	.type _oxide_boot, @function
_oxide_boot:
	# Descending stack at the top of SRAM. The back chain is zero.
	e_lis 1, __stack_top@h
	e_or2i 1, __stack_top@l
	se_li 0, 0
	e_stwu 1, -16(1)
	e_stw 0, 0(1)

	# Machine check on, external interrupts off, until the first task switch.
	# e_rlwinm clears EE (bit 16). e_or2i sets ME (0x1000) and RI (0x0002).
	mfmsr 3
	e_rlwinm 3, 3, 0, 17, 15
	e_or2i 3, 0x1002
	mtmsr 3
	se_isync

	# SWT_0 at 0xFC050000. Unlock, then the NXP startup value with WEN clear.
	e_lis 3, 0xFC05
	e_lis 4, 0
	e_or2i 4, 0xC520
	e_stw 4, 0x10(3)
	e_lis 4, 0
	e_or2i 4, 0xD928
	e_stw 4, 0x10(3)
	e_lis 4, 0xFF00
	e_or2i 4, 0x010A
	e_stw 4, 0(3)

	e_lis 3, __bss_start@h
	e_or2i 3, __bss_start@l
	e_lis 4, __bss_end@h
	e_or2i 4, __bss_end@l
	# Purpose: Zero .bss and copy .data 32 bytes (r24..r31) per step, then a word at a time.
	# Rationale: The OxideRTOS kernel state is 110 KB of .data; a word per step took 2.3 ms at
	#   160 MHz, against well under 1 ms for the C start-up the vendor example ports are measured by.
	# Assumptions: Both sections are word aligned; r24..r31 hold nothing yet.
	# Reference: plans/20261223_044826_kernel-fast-startup.md
	se_li 5, 0
	se_li 24, 0
	se_li 25, 0
	se_li 26, 0
	se_li 27, 0
	se_li 28, 0
	se_li 29, 0
	se_li 30, 0
	se_li 31, 0
	e_addi 6, 4, -32
bss_block:
	se_cmpl 3, 6
	e_bgt bss_zero
	e_stmw 24, 0(3)
	e_addi 3, 3, 32
	e_b bss_block
bss_zero:
	se_cmpl 3, 4
	e_bge bss_done
	e_stw 5, 0(3)
	e_addi 3, 3, 4
	e_b bss_zero
bss_done:
	e_lis 3, __data_start@h
	e_or2i 3, __data_start@l
	e_lis 4, __data_end@h
	e_or2i 4, __data_end@l
	e_lis 5, __data_load@h
	e_or2i 5, __data_load@l
	e_addi 6, 4, -32
data_block:
	se_cmpl 3, 6
	e_bgt data_copy
	e_lmw 24, 0(5)
	e_stmw 24, 0(3)
	e_addi 3, 3, 32
	e_addi 5, 5, 32
	e_b data_block
data_copy:
	se_cmpl 3, 4
	e_bge data_done
	e_lwz 6, 0(5)
	e_stw 6, 0(3)
	e_addi 3, 3, 4
	e_addi 5, 5, 4
	e_b data_copy
data_done:
	# IVPR[0:23] is the 256-byte table. Every Book E offset except external
	# input branches to the fault spin. External input is slot 0x40.
	e_lis 3, oxide_ivpr_base@h
	e_or2i 3, oxide_ivpr_base@l
	mtivpr 3
	se_li 3, 0
	mtspr 400, 3
	mtspr 401, 3
	mtspr 402, 3
	mtspr 403, 3
	mtspr 405, 3
	mtspr 406, 3
	mtspr 407, 3
	mtspr 408, 3
	mtspr 409, 3
	mtspr 410, 3
	mtspr 411, 3
	mtspr 412, 3
	mtspr 413, 3
	mtspr 414, 3
	mtspr 415, 3
	e_lis 3, 0
	e_or2i 3, 0x40
	mtspr 404, 3

	e_bl _start
	e_b _oxide_boot
	.size _oxide_boot, . - _oxide_boot

# Faults and unused Book E offsets spin. The external-input slot is 0x40.
	.section .ivpr, "ax"
	.balign 256
	.globl oxide_ivpr_base
oxide_ivpr_base:
	e_b oxide_fault
	.space 12
	e_b oxide_fault
	.space 12
	e_b oxide_fault
	.space 12
	e_b oxide_fault
	.space 12
	.globl oxide_external_isr
	.type oxide_external_isr, @function
# Purpose: Save the interrupted context, call oxide_on_tick, and return with rfi.
# Rationale: Bytes 0-7 of this frame are the EABI back chain and the LR word that
# the callee writes; SRR0 at 4(r1) was overwritten by oxide_on_tick's LR.
# Reference: plans/20261223_003059_e200-kernel-interrupt-masking.md
oxide_external_isr:
	e_stwu 1, -80(1)
	e_stw 0, 68(1)
	mfsrr0 0
	e_stw 0, 72(1)
	mfsrr1 0
	e_stw 0, 8(1)
	mfcr 0
	e_stw 0, 12(1)
	mflr 0
	e_stw 0, 16(1)
	mfctr 0
	e_stw 0, 20(1)
	mfxer 0
	e_stw 0, 24(1)
	e_stw 3, 28(1)
	e_stw 4, 32(1)
	e_stw 5, 36(1)
	e_stw 6, 40(1)
	e_stw 7, 44(1)
	e_stw 8, 48(1)
	e_stw 9, 52(1)
	e_stw 10, 56(1)
	e_stw 11, 60(1)
	e_stw 12, 64(1)
	e_bl oxide_on_tick
	e_lwz 12, 64(1)
	e_lwz 11, 60(1)
	e_lwz 10, 56(1)
	e_lwz 9, 52(1)
	e_lwz 8, 48(1)
	e_lwz 7, 44(1)
	e_lwz 6, 40(1)
	e_lwz 5, 36(1)
	e_lwz 4, 32(1)
	e_lwz 3, 28(1)
	e_lwz 0, 24(1)
	mtxer 0
	e_lwz 0, 20(1)
	mtctr 0
	e_lwz 0, 16(1)
	mtlr 0
	e_lwz 0, 12(1)
	mtcr 0
	e_lwz 0, 8(1)
	mtsrr1 0
	e_lwz 0, 72(1)
	mtsrr0 0
	e_lwz 0, 68(1)
	e_addi 1, 1, 80
	se_rfi
	.size oxide_external_isr, . - oxide_external_isr

oxide_fault:
	e_b oxide_fault
