# Context switch for the DEVKIT-MPC5744P e200z4251n3 core.
#
# @relation(SRS-ENV-001)
#
# Assembled with powerpc-unknown-eabi-clang -mcpu=e200z4251n3 -mvle.
# The frame matches prepare_stack in src/port.rs: 96 bytes, LR at byte 4,
# CR at byte 8, MSR at byte 12, r14 at byte 16 through r31 at byte 84.
# The stack pointer stored in the kernel is a big-endian u64, so the
# 32-bit pointer is at offset 4. r2 and r13 are left unchanged because
# they are image-wide. MSR is restored so a task switched in from a tick
# interrupt runs with external interrupts enabled.

	.text
	.globl oxide_context_switch
	.type oxide_context_switch, @function
oxide_context_switch:
	e_stwu 1, -96(1)
	mflr 0
	e_stw 0, 4(1)
	mfcr 0
	e_stw 0, 8(1)
	mfmsr 0
	e_stw 0, 12(1)
	e_stw 14, 16(1)
	e_stw 15, 20(1)
	e_stw 16, 24(1)
	e_stw 17, 28(1)
	e_stw 18, 32(1)
	e_stw 19, 36(1)
	e_stw 20, 40(1)
	e_stw 21, 44(1)
	e_stw 22, 48(1)
	e_stw 23, 52(1)
	e_stw 24, 56(1)
	e_stw 25, 60(1)
	e_stw 26, 64(1)
	e_stw 27, 68(1)
	e_stw 28, 72(1)
	e_stw 29, 76(1)
	e_stw 30, 80(1)
	e_stw 31, 84(1)
	e_stw 1, 4(3)
	e_lwz 1, 4(4)
	e_lwz 0, 4(1)
	mtlr 0
	e_lwz 0, 8(1)
	mtcr 0
	e_lwz 14, 16(1)
	e_lwz 15, 20(1)
	e_lwz 16, 24(1)
	e_lwz 17, 28(1)
	e_lwz 18, 32(1)
	e_lwz 19, 36(1)
	e_lwz 20, 40(1)
	e_lwz 21, 44(1)
	e_lwz 22, 48(1)
	e_lwz 23, 52(1)
	e_lwz 24, 56(1)
	e_lwz 25, 60(1)
	e_lwz 26, 64(1)
	e_lwz 27, 68(1)
	e_lwz 28, 72(1)
	e_lwz 29, 76(1)
	e_lwz 30, 80(1)
	e_lwz 31, 84(1)
	e_lwz 0, 12(1)
	e_addi 1, 1, 96
	mtmsr 0
	se_isync
	se_blr
	.size oxide_context_switch, . - oxide_context_switch

# MSR a new task should run with: the current MSR plus external interrupts,
# machine check, and the recoverable-interrupt bit.
# EE is bit 16 (0x8000), ME is bit 19 (0x1000), RI is bit 30 (0x0002).
	.globl oxide_msr_with_ee
	.type oxide_msr_with_ee, @function
oxide_msr_with_ee:
	mfmsr 3
	e_or2i 3, 0x9002
	se_blr
	.size oxide_msr_with_ee, . - oxide_msr_with_ee

# Purpose: Mask external interrupts and return the MSR from before, for irq_restore.
# Rationale: The kernel state is shared with the tick ISR; wrteei is the one-instruction EE clear.
# Reference: plans/20261223_003059_e200-kernel-interrupt-masking.md
	.globl oxide_irq_save
	.type oxide_irq_save, @function
oxide_irq_save:
	mfmsr 3
	wrteei 0
	se_blr
	.size oxide_irq_save, . - oxide_irq_save

# Restore MSR[EE] from a value oxide_irq_save returned.
	.globl oxide_irq_restore
	.type oxide_irq_restore, @function
oxide_irq_restore:
	wrtee 3
	se_blr
	.size oxide_irq_restore, . - oxide_irq_restore
