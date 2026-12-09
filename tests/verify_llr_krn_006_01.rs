//! Host verification for LLR-KRN-006-01, written from the requirement text and STD-KRN-006-01.
//!
//! @relation(LLR-KRN-006-01)
//!
//! LLR-KRN-006-01: When configCHECK_FOR_STACK_OVERFLOW enables it, the OxideRTOS CSCI shall call the
//! stack-overflow hook under the condition the FreeRTOS Kernel V11.3.3 reference gives for that hook.
//!
//! The overflow is a write into the far end of the task's own stack area, where the reference method 2
//! check looks. The hook-call count is the hook pin.

use core::cell::UnsafeCell;
use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

const DEPTH: usize = 1024;

struct Store {
    tcb: UnsafeCell<StaticTask_t>,
    stack: UnsafeCell<[StackType_t; DEPTH]>,
}

// SAFETY: the kernel test lock serializes every use of this storage.
unsafe impl Sync for Store {}

static STORE: Store = Store {
    tcb: UnsafeCell::new(StaticTask_t { bytes: [0; 768] }),
    stack: UnsafeCell::new([0; DEPTH]),
};

static BEFORE: AtomicU32 = AtomicU32::new(u32::MAX);
static AFTER: AtomicU32 = AtomicU32::new(u32::MAX);
static CLEAN: AtomicU32 = AtomicU32::new(u32::MAX);

fn spawn(entry: extern "C" fn(*mut c_void), label: &CStr, priority: u32) -> TaskHandle_t {
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(
            Some(entry),
            label.as_ptr(),
            1024,
            core::ptr::null_mut(),
            priority,
            &mut handle
        ),
        pdPASS
    );
    handle
}

extern "C" fn overflower(_arg: *mut c_void) {
    let base = STORE.stack.get().cast::<StackType_t>();
    let start = OVERFLOW_HITS.load(SeqCst);
    // Switch out and in without an overflow first.
    vTaskDelay(1);
    BEFORE.store(OVERFLOW_HITS.load(SeqCst) - start, SeqCst);
    for word in 0..8 {
        unsafe { core::ptr::write_volatile(base.add(word), 0) };
    }
    vTaskDelay(1);
    vTaskDelay(1);
    AFTER.store(OVERFLOW_HITS.load(SeqCst) - start, SeqCst);
    vTaskEndScheduler();
}

extern "C" fn other(_arg: *mut c_void) {
    loop {
        vTaskDelay(1);
    }
}

#[test]
fn the_hook_runs_after_the_overflow_and_not_before() {
    let _guard = test_lock();
    const { assert!(configCHECK_FOR_STACK_OVERFLOW >= 1) };
    let handle = xTaskCreateStatic(
        Some(overflower),
        c"over".as_ptr(),
        DEPTH as u32,
        core::ptr::null_mut(),
        2,
        STORE.stack.get().cast(),
        STORE.tcb.get(),
    );
    assert!(!handle.is_null());
    spawn(other, c"other", 1);
    vTaskStartScheduler();
    assert_eq!(BEFORE.load(SeqCst), 0);
    assert!(AFTER.load(SeqCst) >= 1);
}

extern "C" fn well_behaved(_arg: *mut c_void) {
    let start = OVERFLOW_HITS.load(SeqCst);
    for _ in 0..5 {
        vTaskDelay(1);
        taskYIELD();
    }
    CLEAN.store(OVERFLOW_HITS.load(SeqCst) - start, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn tasks_inside_their_stacks_do_not_run_the_hook() {
    let _guard = test_lock();
    spawn(well_behaved, c"good", 2);
    spawn(other, c"other", 1);
    vTaskStartScheduler();
    assert_eq!(CLEAN.load(SeqCst), 0);
}
