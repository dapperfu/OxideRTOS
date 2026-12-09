//! Host checks written from the text of LLR-TASK-011-04.
//!
//! @relation(LLR-TASK-011-04)

use core::ffi::c_void;
use oxide_rtos::{pdPASS, test_lock, xTaskCreate, xTaskGetHandle, TaskHandle_t};

extern "C" fn idle_body(_arg: *mut c_void) {}

#[test]
fn existing_name_returns_its_handle_and_missing_name_returns_null() {
    let _guard = test_lock();
    let mut arm: TaskHandle_t = core::ptr::null_mut();
    let mut other: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(
            Some(idle_body),
            c"arm".as_ptr(),
            256,
            core::ptr::null_mut(),
            1,
            &mut arm
        ),
        pdPASS
    );
    assert_eq!(
        xTaskCreate(
            Some(idle_body),
            c"leg".as_ptr(),
            256,
            core::ptr::null_mut(),
            1,
            &mut other
        ),
        pdPASS
    );
    assert_eq!(xTaskGetHandle(c"arm".as_ptr()), arm);
    assert_eq!(xTaskGetHandle(c"leg".as_ptr()), other);
    assert!(xTaskGetHandle(c"missing".as_ptr()).is_null());
}
