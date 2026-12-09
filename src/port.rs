//! Context switch for one core.
//!
//! @relation(SRS-ENV-001)
//! @relation(SRS-PORT-003)
//! @relation(SRS-PORT-004)
//! @relation(SRS-PORT-006)
//! @relation(SRS-PORT-007)
//! @relation(SRS-PORT-008)
//! @relation(SRS-PORT-009)
//! @relation(SRS-PORT-010)
//! @relation(SRS-PORT-011)
//!
//! The switch saves and restores the callee-saved registers and the stack pointer.
//! It does not call a host operating system. On a processor, the tick source enters
//! through [`xPortSysTickHandler`](crate::xPortSysTickHandler).
//!
//! Port selection is driven by `build.rs` (`oxide_port_*` cfgs). Cortex-M7 shares the
//! `thumbv7em-none-eabihf` triple with Cortex-M4F and is selected with `--features cortex-m7`.

#[cfg(oxide_port_x86_64)]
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
#[cfg(oxide_port_e200)]
const E200_FRAME_BYTES: usize = 96;
#[cfg(oxide_port_e200)]
const E200_OFF_LR: usize = 4;
#[cfg(oxide_port_e200)]
const E200_OFF_MSR: usize = 12;

#[cfg(oxide_port_e200)]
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

/// Cortex-M4F / Cortex-M7 cooperative switch (AAPCS, hard-float ABI).
///
/// @relation(SRS-PORT-003)
/// @relation(SRS-PORT-006)
#[cfg(any(oxide_port_cortex_m4f, oxide_port_cortex_m7))]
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
            let sp = (top as *mut u32).sub(frame_words);
            core::ptr::write_bytes(sp, 0, frame_words);
            sp.add(frame_words - 1).write(entry as u32);
            sp as u64
        }
    }
}

/// Cortex-M7 cache/TCM ordering helpers.
///
/// @relation(SRS-PORT-006)
#[cfg(oxide_port_cortex_m7)]
pub mod m7_barriers {
    use core::arch::asm;

    /// Data memory barrier after cache or shared-memory updates.
    #[inline]
    pub fn oxide_port_m7_dmb() {
        // SAFETY: `dmb sy` only orders memory; it has no memory operands.
        unsafe {
            asm!("dmb sy", options(nostack, preserves_flags));
        }
    }

    /// Data synchronization barrier before relying on completed memory ops.
    #[inline]
    pub fn oxide_port_m7_dsb() {
        // SAFETY: `dsb sy` only orders completion; it has no memory operands.
        unsafe {
            asm!("dsb sy", options(nostack, preserves_flags));
        }
    }

    /// Instruction synchronization barrier after MPU or vector-table updates.
    #[inline]
    pub fn oxide_port_m7_isb() {
        // SAFETY: `isb` only flushes the pipeline; it has no memory operands.
        unsafe {
            asm!("isb", options(nostack, preserves_flags));
        }
    }
}

/// Cortex-M33 cooperative switch with interrupt-mask hooks.
///
/// @relation(SRS-PORT-007)
#[cfg(oxide_port_cortex_m33)]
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
        // SAFETY: Caller supplies kernel-owned SP slots.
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
            let frame_words = 16 + 8 + 1;
            let sp = (top as *mut u32).sub(frame_words);
            core::ptr::write_bytes(sp, 0, frame_words);
            sp.add(frame_words - 1).write(entry as u32);
            sp as u64
        }
    }
}

/// Cortex-M33 interrupt mask and TrustZone/MPU hook placeholders.
///
/// @relation(SRS-PORT-007)
#[cfg(oxide_port_cortex_m33)]
pub mod m33_hooks {
    use core::arch::asm;

    /// Mask configurable interrupts (`cpsid i`).
    #[inline]
    pub fn oxide_port_mask_interrupts() {
        // SAFETY: PRIMASK write only; no memory operands.
        unsafe {
            asm!("cpsid i", options(nostack, preserves_flags));
        }
    }

    /// Unmask configurable interrupts (`cpsie i`).
    #[inline]
    pub fn oxide_port_unmask_interrupts() {
        // SAFETY: PRIMASK write only; no memory operands.
        unsafe {
            asm!("cpsie i", options(nostack, preserves_flags));
        }
    }

    /// TrustZone SAU programming hook. Board code fills this; the kernel does not
    /// claim TrustZone certification by calling it.
    #[inline]
    pub fn oxide_port_trustzone_sau_hook() {
        // Integration point only. No SAU registers are programmed here.
    }

    /// PMSAv8 MPU programming hook for board-level region tables.
    #[inline]
    pub fn oxide_port_mpu_hook() {
        // Integration point only. Portable MPU API lives in `crate::mpu`.
    }
}

/// Cortex-M0+ integer-only cooperative switch (Thumb-1).
///
/// @relation(SRS-PORT-008)
#[cfg(oxide_port_cortex_m0plus)]
mod abi {
    use core::arch::global_asm;

    global_asm!(
        r#"
        .syntax unified
        .thumb
        .global oxide_context_switch
        .type oxide_context_switch, %function
        oxide_context_switch:
            push {{r4-r7, lr}}
            mov r2, r8
            mov r3, r9
            mov r4, r10
            mov r5, r11
            push {{r2-r5}}
            str sp, [r0]
            ldr sp, [r1]
            pop {{r2-r5}}
            mov r8, r2
            mov r9, r3
            mov r10, r4
            mov r11, r5
            pop {{r4-r7, pc}}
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
            // High regs r8-r11 (4) + r4-r7 + lr (5) = 9 words.
            let frame_words = 9;
            let sp = (top as *mut u32).sub(frame_words);
            core::ptr::write_bytes(sp, 0, frame_words);
            // `pop {r4-r7, pc}` restores lr/entry last among the low-register group.
            sp.add(frame_words - 1).write(entry as u32);
            sp as u64
        }
    }
}

/// RV32IMAC cooperative switch (ILP32 ABI).
///
/// @relation(SRS-PORT-004)
#[cfg(oxide_port_rv32imac)]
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

/// RV32IMAFC cooperative switch with single-precision FP callee-saved state.
///
/// @relation(SRS-PORT-010)
#[cfg(oxide_port_rv32imafc)]
mod abi {
    use core::arch::global_asm;

    // Integer frame 52 bytes + 12 single-precision words (48) = 100, aligned to 16 -> 112.
    global_asm!(
        r#"
        .global oxide_context_switch
        .type oxide_context_switch, @function
        oxide_context_switch:
            addi sp, sp, -112
            sw ra, 108(sp)
            sw s0, 104(sp)
            sw s1, 100(sp)
            sw s2, 96(sp)
            sw s3, 92(sp)
            sw s4, 88(sp)
            sw s5, 84(sp)
            sw s6, 80(sp)
            sw s7, 76(sp)
            sw s8, 72(sp)
            sw s9, 68(sp)
            sw s10, 64(sp)
            sw s11, 60(sp)
            fsw fs0, 56(sp)
            fsw fs1, 52(sp)
            fsw fs2, 48(sp)
            fsw fs3, 44(sp)
            fsw fs4, 40(sp)
            fsw fs5, 36(sp)
            fsw fs6, 32(sp)
            fsw fs7, 28(sp)
            fsw fs8, 24(sp)
            fsw fs9, 20(sp)
            fsw fs10, 16(sp)
            fsw fs11, 12(sp)
            sw sp, 0(a0)
            lw sp, 0(a1)
            flw fs11, 12(sp)
            flw fs10, 16(sp)
            flw fs9, 20(sp)
            flw fs8, 24(sp)
            flw fs7, 28(sp)
            flw fs6, 32(sp)
            flw fs5, 36(sp)
            flw fs4, 40(sp)
            flw fs3, 44(sp)
            flw fs2, 48(sp)
            flw fs1, 52(sp)
            flw fs0, 56(sp)
            lw s11, 60(sp)
            lw s10, 64(sp)
            lw s9, 68(sp)
            lw s8, 72(sp)
            lw s7, 76(sp)
            lw s6, 80(sp)
            lw s5, 84(sp)
            lw s4, 88(sp)
            lw s3, 92(sp)
            lw s2, 96(sp)
            lw s1, 100(sp)
            lw s0, 104(sp)
            lw ra, 108(sp)
            addi sp, sp, 112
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
        // SAFETY: Caller supplies kernel-owned SP slots.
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
            let frame = top.saturating_sub(112) as *mut u8;
            core::ptr::write_bytes(frame, 0, 112);
            let ra = frame.add(108).cast::<u32>();
            ra.write(entry as u32);
            frame as u64
        }
    }
}

/// RV32IMAFDC cooperative switch with double-precision FP callee-saved state.
///
/// @relation(SRS-PORT-011)
#[cfg(oxide_port_rv32imafdc)]
mod abi {
    use core::arch::global_asm;

    // Integer 52 + 12 doubles (96) = 148, align up to 160.
    global_asm!(
        r#"
        .global oxide_context_switch
        .type oxide_context_switch, @function
        oxide_context_switch:
            addi sp, sp, -160
            sw ra, 156(sp)
            sw s0, 152(sp)
            sw s1, 148(sp)
            sw s2, 144(sp)
            sw s3, 140(sp)
            sw s4, 136(sp)
            sw s5, 132(sp)
            sw s6, 128(sp)
            sw s7, 124(sp)
            sw s8, 120(sp)
            sw s9, 116(sp)
            sw s10, 112(sp)
            sw s11, 108(sp)
            fsd fs0, 96(sp)
            fsd fs1, 88(sp)
            fsd fs2, 80(sp)
            fsd fs3, 72(sp)
            fsd fs4, 64(sp)
            fsd fs5, 56(sp)
            fsd fs6, 48(sp)
            fsd fs7, 40(sp)
            fsd fs8, 32(sp)
            fsd fs9, 24(sp)
            fsd fs10, 16(sp)
            fsd fs11, 8(sp)
            sw sp, 0(a0)
            lw sp, 0(a1)
            fld fs11, 8(sp)
            fld fs10, 16(sp)
            fld fs9, 24(sp)
            fld fs8, 32(sp)
            fld fs7, 40(sp)
            fld fs6, 48(sp)
            fld fs5, 56(sp)
            fld fs4, 64(sp)
            fld fs3, 72(sp)
            fld fs2, 80(sp)
            fld fs1, 88(sp)
            fld fs0, 96(sp)
            lw s11, 108(sp)
            lw s10, 112(sp)
            lw s9, 116(sp)
            lw s8, 120(sp)
            lw s7, 124(sp)
            lw s6, 128(sp)
            lw s5, 132(sp)
            lw s4, 136(sp)
            lw s3, 140(sp)
            lw s2, 144(sp)
            lw s1, 148(sp)
            lw s0, 152(sp)
            lw ra, 156(sp)
            addi sp, sp, 160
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
        // SAFETY: Caller supplies kernel-owned SP slots.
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
            let frame = top.saturating_sub(160) as *mut u8;
            core::ptr::write_bytes(frame, 0, 160);
            let ra = frame.add(156).cast::<u32>();
            ra.write(entry as u32);
            frame as u64
        }
    }
}

/// RV64GC cooperative switch preserving 64-bit integer callee-saved state.
///
/// @relation(SRS-PORT-009)
#[cfg(oxide_port_rv64gc)]
mod abi {
    use core::arch::global_asm;

    global_asm!(
        r#"
        .global oxide_context_switch
        .type oxide_context_switch, @function
        oxide_context_switch:
            addi sp, sp, -112
            sd ra, 104(sp)
            sd s0, 96(sp)
            sd s1, 88(sp)
            sd s2, 80(sp)
            sd s3, 72(sp)
            sd s4, 64(sp)
            sd s5, 56(sp)
            sd s6, 48(sp)
            sd s7, 40(sp)
            sd s8, 32(sp)
            sd s9, 24(sp)
            sd s10, 16(sp)
            sd s11, 8(sp)
            sd sp, 0(a0)
            ld sp, 0(a1)
            ld s11, 8(sp)
            ld s10, 16(sp)
            ld s9, 24(sp)
            ld s8, 32(sp)
            ld s7, 40(sp)
            ld s6, 48(sp)
            ld s5, 56(sp)
            ld s4, 64(sp)
            ld s3, 72(sp)
            ld s2, 80(sp)
            ld s1, 88(sp)
            ld s0, 96(sp)
            ld ra, 104(sp)
            addi sp, sp, 112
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
            let frame = top.saturating_sub(112) as *mut u8;
            core::ptr::write_bytes(frame, 0, 112);
            let ra = frame.add(104).cast::<u64>();
            ra.write(entry as u64);
            frame as u64
        }
    }
}

#[cfg(not(any(
    oxide_port_x86_64,
    oxide_port_e200,
    oxide_port_cortex_m4f,
    oxide_port_cortex_m7,
    oxide_port_cortex_m33,
    oxide_port_cortex_m0plus,
    oxide_port_rv32imac,
    oxide_port_rv32imafc,
    oxide_port_rv32imafdc,
    oxide_port_rv64gc,
)))]
compile_error!("OxideRTOS has no context switch for this architecture.");

#[cfg(any(
    oxide_port_x86_64,
    oxide_port_e200,
    oxide_port_cortex_m4f,
    oxide_port_cortex_m7,
    oxide_port_cortex_m33,
    oxide_port_cortex_m0plus,
    oxide_port_rv32imac,
    oxide_port_rv32imafc,
    oxide_port_rv32imafdc,
    oxide_port_rv64gc,
))]
pub use abi::*;
