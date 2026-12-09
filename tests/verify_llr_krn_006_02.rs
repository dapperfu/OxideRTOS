//! Host verification for LLR-KRN-006-02, written from the requirement text and STD-KRN-006-02.
//!
//! @relation(LLR-KRN-006-02)
//!
//! LLR-KRN-006-02: When configUSE_IDLE_HOOK enables it, the OxideRTOS CSCI shall call the idle hook from
//! the idle task, as the FreeRTOS Kernel V11.3.3 reference describes.
//!
//! The idle-hook pin is the hook-call count. The hook is shown to come from the idle task by running only
//! while every application task is blocked, and not while an application task is ready.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static BLOCKED_HITS: AtomicU32 = AtomicU32::new(0);
static READY_HITS: AtomicU32 = AtomicU32::new(u32::MAX);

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

extern "C" fn app(_arg: *mut c_void) {
    let before = IDLE_HITS.load(SeqCst);
    vTaskDelay(10);
    BLOCKED_HITS.store(IDLE_HITS.load(SeqCst) - before, SeqCst);
    let before = IDLE_HITS.load(SeqCst);
    for _ in 0..10 {
        xPortSysTickHandler();
        taskYIELD();
    }
    READY_HITS.store(IDLE_HITS.load(SeqCst) - before, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn the_idle_hook_runs_from_the_idle_task() {
    let _guard = test_lock();
    assert_eq!(configUSE_IDLE_HOOK, 1);
    spawn(app, c"app", 1);
    vTaskStartScheduler();
    assert!(BLOCKED_HITS.load(SeqCst) >= 1);
    assert_eq!(READY_HITS.load(SeqCst), 0);
}
