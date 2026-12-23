# Purpose: Turn external interrupts on (MSR[EE]) for the bare-metal vendor example ports.
# Rationale: The C examples do this in xcptn_xmpl(); rustc cannot emit VLE, so it lives here.
# Reference: plans/20261223_024108_vendor-examples-rust-ports.md
	.section .text.rt_enable_interrupts, "ax"
	.globl rt_enable_interrupts
	.type rt_enable_interrupts, @function
rt_enable_interrupts:
	wrteei 1
	se_blr
	.size rt_enable_interrupts, . - rt_enable_interrupts
