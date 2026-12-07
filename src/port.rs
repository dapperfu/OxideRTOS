//! Context switch for one core.
//!
//! @relation(SRS-ENV-001)
//!
//! The switch saves and restores the callee-saved registers and the stack pointer.
//! It does not call a host operating system. On a processor, the tick source enters
//! through [`xPortSysTickHandler`](crate::xPortSysTickHandler).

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
