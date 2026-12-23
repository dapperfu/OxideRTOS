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

# Purpose: Turn external interrupts off (MSR[EE]) for the ports' fatal handlers (taskDISABLE_INTERRUPTS).
# Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
	.section .text.rt_disable_interrupts, "ax"
	.globl rt_disable_interrupts
	.type rt_disable_interrupts, @function
rt_disable_interrupts:
	wrteei 0
	se_blr
	.size rt_disable_interrupts, . - rt_disable_interrupts
