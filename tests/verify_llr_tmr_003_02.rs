//! Host verification for LLR-TMR-003-02, written from the requirement text and STD-TMR-003-02.
//!
//! @relation(LLR-TMR-003-02)
//!
//! LLR-TMR-003-02: The OxideRTOS CSCI shall enqueue xTimerStop to the timer service task and return the
//! command-queue result the FreeRTOS Kernel V11.3.3 reference describes.

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicPtr, Ordering};
use oxide_rtos::config::configTIMER_QUEUE_LENGTH;
use oxide_rtos::{
    pdFAIL, pdFALSE, pdPASS, pdTRUE, set_preemption, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler,
    xTaskCreate, xTaskGetTickCount, xTimerCreate, xTimerIsTimerActive, xTimerStart, xTimerStop, TimerHandle_t,
};
use std::sync::Mutex;

static TIMER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static FIRED_AT: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static STOP_CODE: AtomicI32 = AtomicI32::new(-99);
static ACTIVE_AFTER: AtomicI32 = AtomicI32::new(-99);

extern "C" fn record(_t: TimerHandle_t) {
    FIRED_AT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(xTaskGetTickCount());
}

fn reset_marks() {
    FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()).clear();
    STOP_CODE.store(-99, Ordering::SeqCst);
    ACTIVE_AFTER.store(-99, Ordering::SeqCst);
}

extern "C" fn stop_between_periods(_arg: *mut c_void) {
    // Auto-reload period 4 started at tick 0: callbacks due at 4, 8, 12, ...
    vTaskDelay(6);
    let timer = TIMER.load(Ordering::SeqCst) as TimerHandle_t;
    STOP_CODE.store(xTimerStop(timer, 0), Ordering::SeqCst);
    vTaskDelay(1);
    ACTIVE_AFTER.store(xTimerIsTimerActive(timer), Ordering::SeqCst);
    // Two further periods.
    vTaskDelay(8);
    vTaskEndScheduler();
}

extern "C" fn stop_before_first_expiry(_arg: *mut c_void) {
    // Auto-reload period 4 started at tick 0: first callback due at 4. Stop at tick 2.
    vTaskDelay(2);
    let timer = TIMER.load(Ordering::SeqCst) as TimerHandle_t;
    STOP_CODE.store(xTimerStop(timer, 0), Ordering::SeqCst);
    vTaskDelay(1);
    ACTIVE_AFTER.store(xTimerIsTimerActive(timer), Ordering::SeqCst);
    // Two further periods.
    vTaskDelay(8);
    vTaskEndScheduler();
}

extern "C" fn window(_arg: *mut c_void) {
    vTaskDelay(10);
    vTaskEndScheduler();
}

fn auto_reload(period: u32) -> TimerHandle_t {
    let timer = xTimerCreate(c"t".as_ptr(), period, pdTRUE, core::ptr::null_mut(), Some(record));
    assert!(!timer.is_null());
    TIMER.store(timer, Ordering::SeqCst);
    timer
}

#[test]
fn stop_from_task_returns_pass_and_no_callback_follows() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    let timer = auto_reload(4);
    assert_eq!(xTimerStart(timer, 0), pdPASS);
    let code = xTaskCreate(
        Some(stop_between_periods),
        c"stop".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(STOP_CODE.load(Ordering::SeqCst), pdPASS);
    assert_eq!(ACTIVE_AFTER.load(Ordering::SeqCst), pdFALSE, "stopped timer is dormant");
    assert_eq!(
        *FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()),
        vec![4],
        "only the callback before the stop"
    );
}

#[test]
fn stop_before_first_expiry_returns_pass_and_no_callback_runs() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    let timer = auto_reload(4);
    assert_eq!(xTimerStart(timer, 0), pdPASS);
    let code = xTaskCreate(
        Some(stop_before_first_expiry),
        c"stop".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(STOP_CODE.load(Ordering::SeqCst), pdPASS);
    assert_eq!(ACTIVE_AFTER.load(Ordering::SeqCst), pdFALSE, "stopped timer is dormant");
    assert!(
        FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()).is_empty(),
        "no callback after the stop"
    );
}

#[test]
fn stop_before_scheduler_returns_pass_and_timer_never_fires() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    let timer = auto_reload(3);
    assert_eq!(xTimerStart(timer, 0), pdPASS);
    assert_eq!(xTimerStop(timer, 0), pdPASS);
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
    assert!(
        FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()).is_empty(),
        "start then stop leaves the timer dormant"
    );
    assert_ne!(xTimerIsTimerActive(timer), pdTRUE);
}

#[test]
fn stop_with_full_command_queue_and_no_wait_returns_fail() {
    let _guard = test_lock();
    reset_marks();
    let timer = auto_reload(3);
    for _ in 0..configTIMER_QUEUE_LENGTH {
        assert_eq!(xTimerStop(timer, 0), pdPASS, "room in the command queue");
    }
    assert_eq!(xTimerStop(timer, 0), pdFAIL, "full command queue with zero wait");
}
