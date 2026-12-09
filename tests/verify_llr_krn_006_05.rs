//! Host verification for LLR-KRN-006-05, written from the requirement text and STD-KRN-006-05.
//!
//! @relation(LLR-KRN-006-05)
//!
//! LLR-KRN-006-05: When configASSERT is enabled, the OxideRTOS CSCI shall call the assertion hook for the
//! failed checks the FreeRTOS Kernel V11.3.3 reference names.
//!
//! The case of STD-KRN-006-05 is a task priority equal to configMAX_PRIORITIES. The host selects the
//! configASSERT setting with set_asserts.

use core::ffi::c_void;
use core::sync::atomic::Ordering::SeqCst;
use oxide_rtos::*;

extern "C" fn body(_arg: *mut c_void) {}

#[test]
fn a_priority_of_config_max_priorities_runs_the_assertion_hook() {
    let _guard = test_lock();
    set_asserts(true);
    let before = ASSERT_HITS.load(SeqCst);
    let _ = xTaskCreate(
        Some(body),
        c"ceiling".as_ptr(),
        512,
        core::ptr::null_mut(),
        configMAX_PRIORITIES as u32,
        core::ptr::null_mut(),
    );
    assert_eq!(ASSERT_HITS.load(SeqCst), before + 1);
}

#[test]
fn a_legal_priority_does_not_run_the_assertion_hook() {
    let _guard = test_lock();
    set_asserts(true);
    let before = ASSERT_HITS.load(SeqCst);
    let _ = xTaskCreate(
        Some(body),
        c"legal".as_ptr(),
        512,
        core::ptr::null_mut(),
        configMAX_PRIORITIES as u32 - 1,
        core::ptr::null_mut(),
    );
    assert_eq!(ASSERT_HITS.load(SeqCst), before);
}
