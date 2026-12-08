//! Host verification for SRS-STATE-006, written from the requirement text and STD-STATE-006.
//!
//! @relation(SRS-STATE-006)
//!
//! SRS-STATE-006: The OxideRTOS CSCI shall report through xTaskGetSchedulerState whether the scheduler is
//! not started, running, or suspended, using the values the FreeRTOS Kernel V11.3.3 reference assigns to
//! those conditions.
//!
//! The reference values are taskSCHEDULER_SUSPENDED 0, taskSCHEDULER_NOT_STARTED 1, and
//! taskSCHEDULER_RUNNING 2.

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, Ordering::SeqCst};
use oxide_rtos::*;

static RUNNING: AtomicI32 = AtomicI32::new(-9);
static SUSPENDED: AtomicI32 = AtomicI32::new(-9);
static NESTED: AtomicI32 = AtomicI32::new(-9);
static STILL_SUSPENDED: AtomicI32 = AtomicI32::new(-9);
static RESUMED: AtomicI32 = AtomicI32::new(-9);

extern "C" fn probe(_arg: *mut c_void) {
    RUNNING.store(xTaskGetSchedulerState(), SeqCst);
    vTaskSuspendAll();
    SUSPENDED.store(xTaskGetSchedulerState(), SeqCst);
    vTaskSuspendAll();
    NESTED.store(xTaskGetSchedulerState(), SeqCst);
    let _ = xTaskResumeAll();
    STILL_SUSPENDED.store(xTaskGetSchedulerState(), SeqCst);
    let _ = xTaskResumeAll();
    RESUMED.store(xTaskGetSchedulerState(), SeqCst);
    vTaskEndScheduler();
}

#[test]
fn reference_constants_have_the_reference_values() {
    assert_eq!(taskSCHEDULER_SUSPENDED, 0);
    assert_eq!(taskSCHEDULER_NOT_STARTED, 1);
    assert_eq!(taskSCHEDULER_RUNNING, 2);
}

#[test]
fn each_condition_reports_its_reference_value() {
    let _guard = test_lock();
    assert_eq!(xTaskGetSchedulerState(), 1);
    assert_eq!(
        xTaskCreate(
            Some(probe),
            c"probe".as_ptr(),
            1024,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    assert_eq!(xTaskGetSchedulerState(), 1);
    vTaskStartScheduler();
    assert_eq!(RUNNING.load(SeqCst), 2);
    assert_eq!(SUSPENDED.load(SeqCst), 0);
    assert_eq!(NESTED.load(SeqCst), 0);
    assert_eq!(STILL_SUSPENDED.load(SeqCst), 0);
    assert_eq!(RESUMED.load(SeqCst), 2);
}
