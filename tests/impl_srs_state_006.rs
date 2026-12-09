//! Host checks written from the text of SRS-STATE-006.
//!
//! @relation(SRS-STATE-006)

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, Ordering};
use oxide_rtos::{
    pdPASS, taskSCHEDULER_NOT_STARTED, taskSCHEDULER_RUNNING, taskSCHEDULER_SUSPENDED, test_lock, vTaskEndScheduler,
    vTaskStartScheduler, vTaskSuspendAll, xTaskCreate, xTaskGetSchedulerState, xTaskResumeAll,
};

static RUNNING: AtomicI32 = AtomicI32::new(-1);
static SUSPENDED: AtomicI32 = AtomicI32::new(-1);
static RESUMED: AtomicI32 = AtomicI32::new(-1);

extern "C" fn reporter(_arg: *mut c_void) {
    RUNNING.store(xTaskGetSchedulerState(), Ordering::SeqCst);
    vTaskSuspendAll();
    SUSPENDED.store(xTaskGetSchedulerState(), Ordering::SeqCst);
    let _ = xTaskResumeAll();
    RESUMED.store(xTaskGetSchedulerState(), Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn reference_values_are_used() {
    // FreeRTOS Kernel V11.3.3 task.h assigns 0, 1, and 2.
    assert_eq!(taskSCHEDULER_SUSPENDED, 0);
    assert_eq!(taskSCHEDULER_NOT_STARTED, 1);
    assert_eq!(taskSCHEDULER_RUNNING, 2);
    let header = include_str!("../include/FreeRTOS.h");
    assert!(header.contains("#define taskSCHEDULER_SUSPENDED ((BaseType_t)0)"));
    assert!(header.contains("#define taskSCHEDULER_NOT_STARTED ((BaseType_t)1)"));
    assert!(header.contains("#define taskSCHEDULER_RUNNING ((BaseType_t)2)"));
}

#[test]
fn each_condition_reports_its_value() {
    let _guard = test_lock();
    assert_eq!(xTaskGetSchedulerState(), taskSCHEDULER_NOT_STARTED);
    let code = xTaskCreate(
        Some(reporter),
        c"st".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(RUNNING.load(Ordering::SeqCst), taskSCHEDULER_RUNNING);
    assert_eq!(SUSPENDED.load(Ordering::SeqCst), taskSCHEDULER_SUSPENDED);
    assert_eq!(RESUMED.load(Ordering::SeqCst), taskSCHEDULER_RUNNING);
    assert_eq!(xTaskGetSchedulerState(), taskSCHEDULER_NOT_STARTED);
}
