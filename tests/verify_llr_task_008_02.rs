//! Host verification for LLR-TASK-008-02, written from the requirement text and STD-TASK-008-02.
//!
//! @relation(LLR-TASK-008-02)
//!
//! LLR-TASK-008-02: The OxideRTOS CSCI shall return a task priority from uxTaskPriorityGet, treating a
//! null handle as the calling task, as the FreeRTOS Kernel V11.3.3 reference describes.
//!
//! Priorities are set only at creation, so the get service is qualified without the set service.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static OTHER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static OF_OTHER: AtomicU32 = AtomicU32::new(u32::MAX);
static OF_SELF: AtomicU32 = AtomicU32::new(u32::MAX);

fn spawn(entry: extern "C" fn(*mut c_void), label: &CStr, priority: u32) -> TaskHandle_t {
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(
            Some(entry),
            label.as_ptr(),
            512,
            core::ptr::null_mut(),
            priority,
            &mut handle
        ),
        pdPASS
    );
    handle
}

extern "C" fn quiet(_arg: *mut c_void) {
    vTaskDelay(portMAX_DELAY);
}

extern "C" fn asker(_arg: *mut c_void) {
    OF_OTHER.store(uxTaskPriorityGet(OTHER.load(SeqCst)), SeqCst);
    OF_SELF.store(uxTaskPriorityGet(core::ptr::null_mut()), SeqCst);
    vTaskEndScheduler();
}

#[test]
fn handle_query_returns_the_created_priority() {
    let _guard = test_lock();
    let task = spawn(quiet, c"three", 3);
    assert_eq!(uxTaskPriorityGet(task), 3);
    for priority in 0..configMAX_PRIORITIES as u32 {
        let task = spawn(quiet, c"each", priority);
        assert_eq!(uxTaskPriorityGet(task), priority);
    }
}

#[test]
fn null_query_returns_the_caller_priority() {
    let _guard = test_lock();
    OF_OTHER.store(u32::MAX, SeqCst);
    OF_SELF.store(u32::MAX, SeqCst);
    let other = spawn(quiet, c"three", 3);
    OTHER.store(other, SeqCst);
    spawn(asker, c"asker", 2);
    vTaskStartScheduler();
    assert_eq!(OF_OTHER.load(SeqCst), 3);
    assert_eq!(OF_SELF.load(SeqCst), 2);
}
