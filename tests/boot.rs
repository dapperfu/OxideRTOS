//! Scheduler bring-up on the host context switch.
//!
//! @relation(SRS-STATE-002)

use core::ffi::c_void;
use oxide_rtos::{
    pdPASS, taskSCHEDULER_NOT_STARTED, test_lock, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate,
    xTaskGetSchedulerState,
};
use std::sync::atomic::{AtomicU32, Ordering};

static HIT: AtomicU32 = AtomicU32::new(0);

extern "C" fn worker(_arg: *mut c_void) {
    HIT.store(1, Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn task_runs_and_scheduler_returns() {
    let _guard = test_lock();
    HIT.store(0, Ordering::SeqCst);
    let code = xTaskCreate(
        Some(worker),
        c"worker".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(HIT.load(Ordering::SeqCst), 1);
    assert_eq!(xTaskGetSchedulerState(), taskSCHEDULER_NOT_STARTED);
}
