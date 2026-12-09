//! Host checks written from the text of SRS-TIME-009.
//!
//! @relation(SRS-TIME-009)

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, taskYIELD, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler, xPortSysTickHandler, xTaskCreate,
};

static LOW_RUNS: AtomicU32 = AtomicU32::new(0);
static LOW_WHILE_HIGH_READY: AtomicU32 = AtomicU32::new(u32::MAX);
static HIGH_DONE: AtomicBool = AtomicBool::new(false);

extern "C" fn high(_arg: *mut c_void) {
    // The high task stays ready and calls no blocking service, through yields and ticks.
    for _ in 0..50 {
        taskYIELD();
        xPortSysTickHandler();
    }
    LOW_WHILE_HIGH_READY.store(LOW_RUNS.load(Ordering::SeqCst), Ordering::SeqCst);
    HIGH_DONE.store(true, Ordering::SeqCst);
    // Blocking by its own call lets the low task run.
    vTaskDelay(2);
    vTaskEndScheduler();
}

extern "C" fn low(_arg: *mut c_void) {
    loop {
        LOW_RUNS.fetch_add(1, Ordering::SeqCst);
        // The host has no periodic tick, so the low task drives it.
        xPortSysTickHandler();
    }
}

#[test]
fn a_ready_higher_task_is_never_held_back_by_a_ready_lower_task() {
    let _guard = test_lock();
    oxide_rtos::set_preemption(true);
    oxide_rtos::set_time_slicing(true);
    assert_eq!(
        xTaskCreate(
            Some(low),
            c"lo".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    assert_eq!(
        xTaskCreate(
            Some(high),
            c"hi".as_ptr(),
            2048,
            core::ptr::null_mut(),
            3,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert!(HIGH_DONE.load(Ordering::SeqCst));
    assert_eq!(LOW_WHILE_HIGH_READY.load(Ordering::SeqCst), 0);
    assert!(LOW_RUNS.load(Ordering::SeqCst) > 0);
}
