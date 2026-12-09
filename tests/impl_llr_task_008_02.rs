//! Host checks written from the text of LLR-TASK-008-02.
//!
//! @relation(LLR-TASK-008-02)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, test_lock, uxTaskPriorityGet, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate, TaskHandle_t,
};

static SEEN: AtomicU32 = AtomicU32::new(0);

extern "C" fn reader(_arg: *mut c_void) {
    SEEN.store(uxTaskPriorityGet(core::ptr::null_mut()) as u32, Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn handle_query_returns_the_created_priority() {
    let _guard = test_lock();
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    let code = xTaskCreate(
        Some(reader),
        c"p3".as_ptr(),
        2048,
        core::ptr::null_mut(),
        3,
        &mut handle,
    );
    assert_eq!(code, pdPASS);
    assert_eq!(uxTaskPriorityGet(handle), 3);
}

#[test]
fn null_query_returns_the_caller_priority() {
    let _guard = test_lock();
    SEEN.store(99, Ordering::SeqCst);
    let code = xTaskCreate(
        Some(reader),
        c"p3".as_ptr(),
        2048,
        core::ptr::null_mut(),
        3,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(SEEN.load(Ordering::SeqCst), 3);
}
