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
//!
//! @relation(SRS-PORT-003)
//! @relation(SRS-PORT-004)
//!
//! Cortex-M4F (`thumbv7em-none-eabihf`) and RV32IMAC (`riscv32imac-unknown-none-elf`)
//! ports provide cooperative callee-saved context switches. Exception-entry tick
//! integration and MPU region programming remain platform responsibilities documented
//! with each target.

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
#[cfg(target_arch = "powerpc")]
const E200_OFF_LR: usize = 4;
#[cfg(target_arch = "powerpc")]
const E200_OFF_MSR: usize = 12;

#[cfg(target_arch = "powerpc")]
mod abi {
    use super::{E200_FRAME_BYTES, E200_OFF_LR, E200_OFF_MSR};

    extern "C" {
        fn oxide_context_switch(old_sp: *mut u64, new_sp: *mut u64);
        fn oxide_msr_with_ee() -> u32;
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
    /// `bytes` is at least the 96-byte frame written by this function.
    pub unsafe fn prepare_stack(stack: *mut u8, bytes: usize, entry: usize) -> u64 {
        // SAFETY: The caller provides the task stack. The frame is written at the high
        // end and remains inside that stack because the caller sized it for a frame.
        unsafe {
            let mut top = stack.add(bytes) as usize;
            top &= !7;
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

/// Cortex-M4F / ARMv7E-M cooperative switch (AAPCS, hard-float ABI).
///
/// @relation(SRS-PORT-003)
#[cfg(all(target_arch = "arm", target_os = "none"))]
mod abi {
    use core::arch::global_asm;

    global_asm!(
        r#"
        .syntax unified
        .thumb
        .global oxide_context_switch
        .type oxide_context_switch, %function
        oxide_context_switch:
            vstmdb sp!, {{s16-s31}}
            push {{r4-r11, lr}}
            str sp, [r0]
            ldr sp, [r1]
            pop {{r4-r11, lr}}
            vldmia sp!, {{s16-s31}}
            bx lr
        "#
    );

    extern "C" {
        fn oxide_context_switch(old_sp: *mut u64, new_sp: *mut u64);
    }

    /// Switch from the stack described by `old_sp` to the stack described by `new_sp`.
    ///
    /// # Safety
    ///
    /// Both pointers address stored stack pointers owned by the kernel.
    pub unsafe fn switch(old_sp: *mut u64, new_sp: *mut u64) {
        // SAFETY: Caller supplies kernel-owned SP slots. Assembly saves r4-r11 and lr.
        unsafe { oxide_context_switch(old_sp, new_sp) }
    }

    /// Build the initial stack frame of a task that has not run yet.
    ///
    /// # Safety
    ///
    /// `stack` points at `bytes` writable bytes. `entry` is the task trampoline.
    pub unsafe fn prepare_stack(stack: *mut u8, bytes: usize, entry: usize) -> u64 {
        // SAFETY: Caller owns the task stack. Frame is written at the high end.
        unsafe {
            let mut top = stack.add(bytes) as usize;
            top &= !7;
            // 16 FPU words + 8 GPRs + LR.
            let frame_words = 16 + 8 + 1;
            let mut sp = (top as *mut u32).sub(frame_words);
            core::ptr::write_bytes(sp, 0, frame_words);
            sp.add(frame_words - 1).write(entry as u32);
            sp as u64
        }
    }
}

/// RV32IMAC cooperative switch (ILP32 ABI).
///
/// Privileged architecture: machine-mode timer and interrupt routing are supplied by
/// the platform. This port saves integer callee-saved state only.
///
/// @relation(SRS-PORT-004)
#[cfg(all(target_arch = "riscv32", target_feature = "m", target_feature = "a"))]
mod abi {
    use core::arch::global_asm;

    global_asm!(
        r#"
        .global oxide_context_switch
        .type oxide_context_switch, @function
        oxide_context_switch:
            addi sp, sp, -52
            sw ra, 48(sp)
            sw s0, 44(sp)
            sw s1, 40(sp)
            sw s2, 36(sp)
            sw s3, 32(sp)
            sw s4, 28(sp)
            sw s5, 24(sp)
            sw s6, 20(sp)
            sw s7, 16(sp)
            sw s8, 12(sp)
            sw s9, 8(sp)
            sw s10, 4(sp)
            sw s11, 0(sp)
            sw sp, 0(a0)
            lw sp, 0(a1)
            lw s11, 0(sp)
            lw s10, 4(sp)
            lw s9, 8(sp)
            lw s8, 12(sp)
            lw s7, 16(sp)
            lw s6, 20(sp)
            lw s5, 24(sp)
            lw s4, 28(sp)
            lw s3, 32(sp)
            lw s2, 36(sp)
            lw s1, 40(sp)
            lw s0, 44(sp)
            lw ra, 48(sp)
            addi sp, sp, 52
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
    /// Both pointers address stored stack pointers owned by the kernel.
    pub unsafe fn switch(old_sp: *mut u64, new_sp: *mut u64) {
        // SAFETY: Caller supplies kernel-owned SP slots. Assembly saves s0-s11 and ra.
        unsafe { oxide_context_switch(old_sp, new_sp) }
    }

    /// Build the initial stack frame of a task that has not run yet.
    ///
    /// # Safety
    ///
    /// `stack` points at `bytes` writable bytes. `entry` is the task trampoline.
    pub unsafe fn prepare_stack(stack: *mut u8, bytes: usize, entry: usize) -> u64 {
        // SAFETY: Caller owns the task stack. Frame is written at the high end.
        unsafe {
            let mut top = stack.add(bytes) as usize;
            top &= !15;
            let frame = top.saturating_sub(52) as *mut u8;
            core::ptr::write_bytes(frame, 0, 52);
            let ra = frame.add(48).cast::<u32>();
            ra.write(entry as u32);
            frame as u64
        }
    }
}

#[cfg(not(any(
    target_arch = "x86_64",
    target_arch = "powerpc",
    all(target_arch = "arm", target_os = "none"),
    all(target_arch = "riscv32", target_feature = "m", target_feature = "a"),
)))]
compile_error!("OxideRTOS has no context switch for this architecture.");

#[cfg(any(
    target_arch = "x86_64",
    target_arch = "powerpc",
    all(target_arch = "arm", target_os = "none"),
    all(target_arch = "riscv32", target_feature = "m", target_feature = "a"),
))]
pub use abi::*;
