//! Host checks written from the text of LLR-TASK-011-02.
//!
//! @relation(LLR-TASK-011-02)

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicBool, Ordering};
use oxide_rtos::{pcTaskGetName, pdPASS, test_lock, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate, TaskHandle_t};

static NULL_NAME_OK: AtomicBool = AtomicBool::new(false);

fn text(name: *const i8) -> &'static str {
    assert!(!name.is_null());
    unsafe { CStr::from_ptr(name) }.to_str().unwrap()
}

extern "C" fn arm(_arg: *mut c_void) {
    NULL_NAME_OK.store(text(pcTaskGetName(core::ptr::null_mut())) == "arm", Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn handle_and_null_handle_return_the_queried_task_name() {
    let _guard = test_lock();
    NULL_NAME_OK.store(false, Ordering::SeqCst);
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    let code = xTaskCreate(Some(arm), c"arm".as_ptr(), 2048, core::ptr::null_mut(), 1, &mut handle);
    assert_eq!(code, pdPASS);
    assert_eq!(text(pcTaskGetName(handle)), "arm");
    vTaskStartScheduler();
    assert!(NULL_NAME_OK.load(Ordering::SeqCst));
}
