//! Verification-build application hooks.
//!
//! These symbols exist so host tests and examples link without an application image.
//! The qualified configuration does not compile this module. A qualified application
//! supplies the hook functions itself.

use crate::types::{StackType_t, StaticTask_t, TaskHandle_t};
use core::cell::UnsafeCell;
use core::ffi::c_char;
use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};

/// Times the idle hook has run in this process.
pub static IDLE_HITS: AtomicU32 = AtomicU32::new(0);
/// @relation(LLR-KRN-006-02)
///
/// Task that was running when the idle hook last ran.
pub static IDLE_HOOK_TASK: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
/// Times the tick hook has run in this process.
pub static TICK_HITS: AtomicU32 = AtomicU32::new(0);
/// @relation(LLR-KRN-006-03)
///
/// Tick count the tick hook last read with the interrupt-context query.
pub static TICK_HOOK_TICK: AtomicU32 = AtomicU32::new(0);
/// Times the allocation-failure hook has run in this process.
pub static MALLOC_FAIL_HITS: AtomicU32 = AtomicU32::new(0);
/// Times the assert hook has run in this process.
pub static ASSERT_HITS: AtomicU32 = AtomicU32::new(0);
/// Times the stack-overflow hook has run in this process.
pub static OVERFLOW_HITS: AtomicU32 = AtomicU32::new(0);

struct IdleStore {
    tcb: UnsafeCell<StaticTask_t>,
    stack: UnsafeCell<[StackType_t; 2048]>,
}

struct TimerStore {
    tcb: UnsafeCell<StaticTask_t>,
    stack: UnsafeCell<[StackType_t; 2048]>,
}

// SAFETY: host tests hold the kernel test lock, so these buffers have one writer.
unsafe impl Sync for IdleStore {}
unsafe impl Sync for TimerStore {}

static IDLE: IdleStore = IdleStore {
    tcb: UnsafeCell::new(StaticTask_t { bytes: [0; 768] }),
    stack: UnsafeCell::new([0; 2048]),
};

static TIMER: TimerStore = TimerStore {
    tcb: UnsafeCell::new(StaticTask_t { bytes: [0; 768] }),
    stack: UnsafeCell::new([0; 2048]),
};

/// @relation(LLR-KRN-006-02)
#[no_mangle]
pub extern "C" fn vApplicationIdleHook() {
    IDLE_HITS.fetch_add(1, Ordering::SeqCst);
    IDLE_HOOK_TASK.store(crate::kernel::xTaskGetCurrentTaskHandle(), Ordering::SeqCst);
}

/// @relation(LLR-KRN-006-03)
#[no_mangle]
pub extern "C" fn vApplicationTickHook() {
    TICK_HITS.fetch_add(1, Ordering::SeqCst);
    TICK_HOOK_TICK.store(crate::kernel::xTaskGetTickCountFromISR(), Ordering::SeqCst);
}

/// @relation(LLR-KRN-006-04)
#[no_mangle]
pub extern "C" fn vApplicationMallocFailedHook() {
    MALLOC_FAIL_HITS.fetch_add(1, Ordering::SeqCst);
}

/// @relation(LLR-KRN-006-05)
#[no_mangle]
pub extern "C" fn vApplicationAssertHook() {
    ASSERT_HITS.fetch_add(1, Ordering::SeqCst);
}

/// @relation(LLR-KRN-006-01)
#[no_mangle]
pub extern "C" fn vApplicationStackOverflowHook(_task: TaskHandle_t, _name: *mut c_char) {
    OVERFLOW_HITS.fetch_add(1, Ordering::SeqCst);
}

/// @relation(SRS-KRN-004)
#[no_mangle]
pub extern "C" fn vApplicationGetIdleTaskMemory(
    tcb: *mut *mut StaticTask_t,
    stack: *mut *mut StackType_t,
    words: *mut u32,
) {
    // SAFETY: the buffers outlive the scheduler, and the test lock serializes callers.
    unsafe {
        *tcb = IDLE.tcb.get();
        *stack = (*IDLE.stack.get()).as_mut_ptr();
        *words = 2048;
    }
}

/// @relation(SRS-KRN-005)
#[no_mangle]
pub extern "C" fn vApplicationGetTimerTaskMemory(
    tcb: *mut *mut StaticTask_t,
    stack: *mut *mut StackType_t,
    words: *mut u32,
) {
    // SAFETY: same lifetime and locking rule as the idle-task buffers.
    unsafe {
        *tcb = TIMER.tcb.get();
        *stack = (*TIMER.stack.get()).as_mut_ptr();
        *words = 2048;
    }
}
