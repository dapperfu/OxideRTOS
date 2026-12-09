//! Host checks written from the text of SRS-TASK-003.
//!
//! @relation(SRS-TASK-003)

use core::ffi::c_void;
use core::sync::atomic::Ordering;
use oxide_rtos::{
    configMAX_PRIORITIES, pdPASS, set_asserts, test_lock, uxTaskPriorityGet, vTaskPrioritySet, xTaskCreate,
    TaskHandle_t, ASSERT_HITS,
};

extern "C" fn parked(_arg: *mut c_void) {}

fn create_at(priority: u32) -> TaskHandle_t {
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    let code = xTaskCreate(
        Some(parked),
        c"p".as_ptr(),
        256,
        core::ptr::null_mut(),
        priority,
        &mut handle,
    );
    assert_eq!(code, pdPASS);
    handle
}

#[test]
fn with_assertions_enabled_the_assertion_hook_runs() {
    let _guard = test_lock();
    set_asserts(true);
    let before = ASSERT_HITS.load(Ordering::SeqCst);
    let task = create_at(configMAX_PRIORITIES as u32);
    assert_eq!(ASSERT_HITS.load(Ordering::SeqCst), before + 1);
    let before = ASSERT_HITS.load(Ordering::SeqCst);
    vTaskPrioritySet(task, configMAX_PRIORITIES as u32 + 3);
    assert_eq!(ASSERT_HITS.load(Ordering::SeqCst), before + 1);
}

#[test]
fn with_assertions_disabled_the_task_runs_at_max_minus_one() {
    let _guard = test_lock();
    set_asserts(false);
    let before = ASSERT_HITS.load(Ordering::SeqCst);
    let task = create_at(configMAX_PRIORITIES as u32);
    assert_eq!(uxTaskPriorityGet(task), configMAX_PRIORITIES as u32 - 1);
    let other = create_at(1);
    vTaskPrioritySet(other, configMAX_PRIORITIES as u32 + 3);
    assert_eq!(uxTaskPriorityGet(other), configMAX_PRIORITIES as u32 - 1);
    assert_eq!(ASSERT_HITS.load(Ordering::SeqCst), before);
    set_asserts(true);
}

#[test]
fn priority_below_the_limit_is_kept() {
    let _guard = test_lock();
    let before = ASSERT_HITS.load(Ordering::SeqCst);
    let task = create_at(configMAX_PRIORITIES as u32 - 1);
    assert_eq!(uxTaskPriorityGet(task), configMAX_PRIORITIES as u32 - 1);
    assert_eq!(ASSERT_HITS.load(Ordering::SeqCst), before);
}
