//! Host verification for SRS-TMR-004, written from the requirement text and STD-TMR-004.
//!
//! @relation(SRS-TMR-004)
//!
//! SRS-TMR-004: The OxideRTOS CSCI shall restart an auto-reload timer for the same period after its callback
//! and leave a one-shot timer stopped after its callback.

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicPtr, Ordering};
use oxide_rtos::{
    pdFALSE, pdPASS, pdTRUE, set_preemption, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler,
    xTaskCreate, xTaskGetTickCount, xTimerCreate, xTimerIsTimerActive, xTimerStart, TimerHandle_t,
};
use std::sync::Mutex;

static AUTO: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static ONCE: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static AUTO_AT: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static ONCE_AT: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static AUTO_ACTIVE: AtomicI32 = AtomicI32::new(-99);
static ONCE_ACTIVE: AtomicI32 = AtomicI32::new(-99);

extern "C" fn auto_cb(_t: TimerHandle_t) {
    AUTO_AT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(xTaskGetTickCount());
}

extern "C" fn once_cb(_t: TimerHandle_t) {
    ONCE_AT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(xTaskGetTickCount());
}

extern "C" fn window(_arg: *mut c_void) {
    // Period 4: three periods end at tick 12. Sample state at tick 13.
    vTaskDelay(13);
    AUTO_ACTIVE.store(
        xTimerIsTimerActive(AUTO.load(Ordering::SeqCst) as TimerHandle_t),
        Ordering::SeqCst,
    );
    ONCE_ACTIVE.store(
        xTimerIsTimerActive(ONCE.load(Ordering::SeqCst) as TimerHandle_t),
        Ordering::SeqCst,
    );
    vTaskEndScheduler();
}

#[test]
fn auto_reload_repeats_at_period_and_one_shot_fires_once_then_stops() {
    let _guard = test_lock();
    AUTO_AT.lock().unwrap_or_else(|e| e.into_inner()).clear();
    ONCE_AT.lock().unwrap_or_else(|e| e.into_inner()).clear();
    set_preemption(true);
    let auto = xTimerCreate(c"auto".as_ptr(), 4, pdTRUE, core::ptr::null_mut(), Some(auto_cb));
    let once = xTimerCreate(c"once".as_ptr(), 4, pdFALSE, core::ptr::null_mut(), Some(once_cb));
    assert!(!auto.is_null() && !once.is_null());
    AUTO.store(auto, Ordering::SeqCst);
    ONCE.store(once, Ordering::SeqCst);
    assert_eq!(xTimerStart(auto, 0), pdPASS);
    assert_eq!(xTimerStart(once, 0), pdPASS);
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
        *AUTO_AT.lock().unwrap_or_else(|e| e.into_inner()),
        vec![4, 8, 12],
        "auto-reload restarts for the same period"
    );
    assert_eq!(
        *ONCE_AT.lock().unwrap_or_else(|e| e.into_inner()),
        vec![4],
        "one-shot callback once"
    );
    assert_eq!(AUTO_ACTIVE.load(Ordering::SeqCst), pdTRUE, "auto-reload still running");
    assert_eq!(
        ONCE_ACTIVE.load(Ordering::SeqCst),
        pdFALSE,
        "one-shot stopped after its callback"
    );
}
