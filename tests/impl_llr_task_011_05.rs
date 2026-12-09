//! Host checks written from the text of LLR-TASK-011-05.
//!
//! @relation(LLR-TASK-011-05)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, test_lock, uxTaskGetNumberOfTasks, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate,
    xTaskGetIdleTaskHandle,
};

static BEFORE: AtomicU32 = AtomicU32::new(0);
static AFTER: AtomicU32 = AtomicU32::new(0);
static IDLE_SEEN: AtomicU32 = AtomicU32::new(0);

extern "C" fn parked(_arg: *mut c_void) {}

extern "C" fn counter(_arg: *mut c_void) {
    IDLE_SEEN.store(u32::from(!xTaskGetIdleTaskHandle().is_null()), Ordering::SeqCst);
    BEFORE.store(uxTaskGetNumberOfTasks(), Ordering::SeqCst);
    let code = xTaskCreate(
        Some(parked),
        c"extra".as_ptr(),
        256,
        core::ptr::null_mut(),
        0,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    AFTER.store(uxTaskGetNumberOfTasks(), Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn count_includes_the_idle_task_and_grows_by_one_per_creation() {
    let _guard = test_lock();
    let code = xTaskCreate(
        Some(counter),
        c"count".as_ptr(),
        2048,
        core::ptr::null_mut(),
        2,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    let created = uxTaskGetNumberOfTasks();
    assert_eq!(created, 1);
    vTaskStartScheduler();
    assert_eq!(IDLE_SEEN.load(Ordering::SeqCst), 1);
    let before = BEFORE.load(Ordering::SeqCst);
    // The application task, the idle task, and the timer service task with configUSE_TIMERS 1.
    assert_eq!(before, created + 2);
    assert_eq!(AFTER.load(Ordering::SeqCst), before + 1);
}
