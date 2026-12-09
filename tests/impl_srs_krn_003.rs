//! Host checks written from the text of SRS-KRN-003.
//!
//! @relation(SRS-KRN-003)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, test_lock, vTaskEndScheduler, vTaskStartScheduler, vTaskSuspendAll, xPortSysTickHandler, xTaskCreate,
    xTaskGetTickCount, xTaskResumeAll, TICK_HITS,
};

static DURING: AtomicU32 = AtomicU32::new(u32::MAX);
static AFTER: AtomicU32 = AtomicU32::new(u32::MAX);
static TICKS: AtomicU32 = AtomicU32::new(u32::MAX);

extern "C" fn suspender(_arg: *mut c_void) {
    let hits = TICK_HITS.load(Ordering::SeqCst);
    let tick = xTaskGetTickCount();
    vTaskSuspendAll();
    for _ in 0..4 {
        xPortSysTickHandler();
    }
    // Interrupts are not masked, so the tick and its hook run during the suspension.
    DURING.store(TICK_HITS.load(Ordering::SeqCst) - hits, Ordering::SeqCst);
    xTaskResumeAll();
    // The pended ticks are applied once, and their hooks do not run a second time.
    AFTER.store(TICK_HITS.load(Ordering::SeqCst) - hits, Ordering::SeqCst);
    TICKS.store(xTaskGetTickCount().wrapping_sub(tick), Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn the_tick_hook_runs_during_the_suspension_and_is_not_repeated_on_resume() {
    let _guard = test_lock();
    assert_eq!(
        xTaskCreate(
            Some(suspender),
            c"s".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(DURING.load(Ordering::SeqCst), 4);
    assert_eq!(AFTER.load(Ordering::SeqCst), 4);
    assert_eq!(TICKS.load(Ordering::SeqCst), 4);
}
