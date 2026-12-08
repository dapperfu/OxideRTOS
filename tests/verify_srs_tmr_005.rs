//! Host verification for SRS-TMR-005, written from the requirement text and STD-TMR-005.
//!
//! @relation(SRS-TMR-005)
//!
//! SRS-TMR-005: The OxideRTOS CSCI shall run the timer service task at the priority configTIMER_TASK_PRIORITY.

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{
    configTIMER_TASK_PRIORITY, pdFALSE, pdPASS, set_preemption, test_lock, uxTaskPriorityGet, vTaskDelay,
    vTaskEndScheduler, vTaskStartScheduler, xTaskCreate, xTimerCreate, xTimerStart, TimerHandle_t,
};

static CALLBACK_PRIORITY: AtomicU32 = AtomicU32::new(u32::MAX);

extern "C" fn read_priority(_t: TimerHandle_t) {
    CALLBACK_PRIORITY.store(uxTaskPriorityGet(core::ptr::null_mut()), Ordering::SeqCst);
}

extern "C" fn window(_arg: *mut c_void) {
    vTaskDelay(4);
    vTaskEndScheduler();
}

#[test]
fn timer_callback_reads_config_timer_task_priority() {
    let _guard = test_lock();
    CALLBACK_PRIORITY.store(u32::MAX, Ordering::SeqCst);
    set_preemption(true);
    let timer = xTimerCreate(c"prio".as_ptr(), 2, pdFALSE, core::ptr::null_mut(), Some(read_priority));
    assert!(!timer.is_null());
    assert_eq!(xTimerStart(timer, 0), pdPASS);
    let code = xTaskCreate(
        Some(window),
        c"window".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(
        CALLBACK_PRIORITY.load(Ordering::SeqCst),
        configTIMER_TASK_PRIORITY as u32
    );
}
