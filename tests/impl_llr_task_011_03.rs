//! Host checks written from the text of LLR-TASK-011-03.
//!
//! @relation(LLR-TASK-011-03)

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, Ordering};
use oxide_rtos::{
    test_lock, vTaskEndScheduler, vTaskStartScheduler, xTaskCreateStatic, xTaskGetCurrentTaskHandle, StackType_t,
    StaticTask_t,
};

static SEEN: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

extern "C" fn reporter(_arg: *mut c_void) {
    SEEN.store(xTaskGetCurrentTaskHandle(), Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn current_handle_equals_the_static_create_handle() {
    let _guard = test_lock();
    SEEN.store(core::ptr::null_mut(), Ordering::SeqCst);
    let mut tcb = StaticTask_t { bytes: [0; 768] };
    let mut stack = vec![0 as StackType_t; 2048];
    let handle = xTaskCreateStatic(
        Some(reporter),
        c"cur".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        stack.as_mut_ptr(),
        &mut tcb,
    );
    assert!(!handle.is_null());
    vTaskStartScheduler();
    assert_eq!(SEEN.load(Ordering::SeqCst), handle);
}
