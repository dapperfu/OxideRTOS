//! Context switch for one core.
//!
//! @relation(SRS-ENV-001)
//!
//! The switch saves and restores the callee-saved registers and the stack pointer.
//! It does not call a host operating system. On a processor, the tick source enters
//! through [`xPortSysTickHandler`](crate::xPortSysTickHandler).
//!
//! The host build uses the x86_64 System V switch. The DEVKIT-MPC5744P build uses
//! the VLE switch in `port_e200.s`, assembled by `powerpc-unknown-eabi-clang` for
//! the e200z4251n3 core. That compiler is a development compiler. It is not a
//! qualified certification-build tool.

#[cfg(target_arch = "x86_64")]
mod abi {
    use core::arch::global_asm;

    global_asm!(
        r#"
        .global oxide_context_switch
        .type oxide_context_switch, @function
        oxide_context_switch:
            push rbx
            push rbp
            push r12
            push r13
            push r14
            push r15
            mov [rdi], rsp
            mov rsp, [rsi]
            pop r15
            pop r14
            pop r13
            pop r12
            pop rbp
            pop rbx
            ret
        "#
    );

    extern "C" {
        fn oxide_context_switch(old_sp: *mut u64, new_sp: *mut u64);
    }

    /// Purpose: Interrupt mask for kernel access; the host has no interrupts to mask.
    /// Reference: plans/20261223_003059_e200-kernel-interrupt-masking.md
    pub fn irq_save() -> u32 {
        0
    }

    /// Undo [`irq_save`]; nothing to restore on the host.
    pub fn irq_restore(_saved: u32) {}

    /// Switch from the stack described by `old_sp` to the stack described by `new_sp`.
    ///
    /// # Safety
    ///
    /// Both pointers address stored stack pointers. `new_sp`'s value is a stack prepared
    /// by the kernel, or a stack saved by a previous switch. The caller is not holding a
    /// reference into the outgoing stack frame that must be live across the switch.
    pub unsafe fn switch(old_sp: *mut u64, new_sp: *mut u64) {
        // SAFETY: The caller provides kernel-owned stack pointer slots. The assembly
        // saves the callee-saved registers required by the System V ABI and restores
        // the incoming task's registers. It does not dereference any other pointer.
        unsafe { oxide_context_switch(old_sp, new_sp) }
    }

    /// Build the initial stack frame of a task that has not run yet.
    ///
    /// # Safety
    ///
    /// `stack` points at `bytes` writable bytes. `entry` is the task trampoline.
    pub unsafe fn prepare_stack(stack: *mut u8, bytes: usize, entry: usize) -> u64 {
        // SAFETY: The caller provides the task stack. The frame is written at the high
        // end and remains inside that stack because the caller sized it for a frame.
        unsafe {
            let mut top = stack.add(bytes) as usize;
            top &= !15;
            top = top.saturating_sub(8);
            let mut sp = top as *mut u64;
            sp = sp.sub(1);
            sp.write(entry as u64);
            for _ in 0..6 {
                sp = sp.sub(1);
                sp.write(0);
            }
            sp as u64
        }
    }
}

/// VLE frame shared with `src/port_e200.s`.
#[cfg(target_arch = "powerpc")]
const E200_FRAME_BYTES: usize = 96;
/// Back chain (zero, ends the chain) and LR save word the EABI keeps above r1, padded to 16.
#[cfg(target_arch = "powerpc")]
const E200_CALLER_BYTES: usize = 16;
#[cfg(target_arch = "powerpc")]
const E200_OFF_LR: usize = 4;
#[cfg(target_arch = "powerpc")]
const E200_OFF_MSR: usize = 12;

#[cfg(target_arch = "powerpc")]
mod abi {
    use super::{E200_CALLER_BYTES, E200_FRAME_BYTES, E200_OFF_LR, E200_OFF_MSR};

    extern "C" {
        fn oxide_context_switch(old_sp: *mut u64, new_sp: *mut u64);
        fn oxide_msr_with_ee() -> u32;
        fn oxide_irq_save() -> u32;
        fn oxide_irq_restore(saved: u32);
    }

    /// Purpose: Mask external interrupts and return the previous MSR for [`irq_restore`].
    /// Rationale: The tick ISR uses the same kernel state as tasks; MSR[EE] is the one mask both share.
    /// Reference: plans/20261223_003059_e200-kernel-interrupt-masking.md
    pub fn irq_save() -> u32 {
        // SAFETY: reads MSR and clears EE; touches no memory.
        unsafe { oxide_irq_save() }
    }

    /// Restore MSR[EE] from a value [`irq_save`] returned.
    pub fn irq_restore(saved: u32) {
        // SAFETY: writes only MSR[EE] from a value irq_save read.
        unsafe { oxide_irq_restore(saved) }
    }

    /// Switch from the stack described by `old_sp` to the stack described by `new_sp`.
    ///
    /// # Safety
    ///
    /// Both pointers address stored stack pointers. `new_sp`'s value is a stack prepared
    /// by the kernel, or a stack saved by a previous switch. The caller is not holding a
    /// reference into the outgoing stack frame that must be live across the switch.
    pub unsafe fn switch(old_sp: *mut u64, new_sp: *mut u64) {
        // SAFETY: The caller provides kernel-owned stack pointer slots. The VLE assembly
        // in port_e200.s saves the EABI callee-saved registers and restores the incoming
        // task. It does not dereference any other pointer.
        unsafe { oxide_context_switch(old_sp, new_sp) }
    }

    /// Build the initial stack frame of a task that has not run yet.
    ///
    /// # Safety
    ///
    /// `stack` points at `bytes` writable bytes. `entry` is the task trampoline.
    /// `bytes` is at least the 112 bytes (frame plus caller words) written by this function.
    pub unsafe fn prepare_stack(stack: *mut u8, bytes: usize, entry: usize) -> u64 {
        // SAFETY: The caller provides the task stack. The frame is written at the high
        // end and remains inside that stack because the caller sized it for a frame.
        unsafe {
            /* Purpose: Leave the EABI back chain and LR save words above the first frame.
             * Rationale: After the switch pops its frame, r1 is `top`; the task's first call
             * stores LR at 4(r1). Without this room it wrote into the TCB above the stack.
             * Reference: plans/20261223_003059_e200-kernel-interrupt-masking.md */
            let mut top = stack.add(bytes) as usize;
            top &= !15;
            top = top.saturating_sub(E200_CALLER_BYTES);
            core::ptr::write_bytes(top as *mut u8, 0, E200_CALLER_BYTES);
            let sp = top.saturating_sub(E200_FRAME_BYTES);
            let frame = sp as *mut u8;
            core::ptr::write_bytes(frame, 0, E200_FRAME_BYTES);
            let lr = frame.add(E200_OFF_LR).cast::<u32>();
            lr.write(entry as u32);
            // External interrupts are enabled in the stored MSR so the tick can
            // preempt the task. The value also keeps machine-check and recoverable
            // interrupt state from the core that created the task.
            let msr = frame.add(E200_OFF_MSR).cast::<u32>();
            msr.write(oxide_msr_with_ee());
            sp as u64
        }
    }
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "powerpc")))]
compile_error!("OxideRTOS has no context switch for this architecture.");

#[cfg(any(target_arch = "x86_64", target_arch = "powerpc"))]
pub use abi::*;
