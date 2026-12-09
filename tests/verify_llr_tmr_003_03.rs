//! Host verification for LLR-TMR-003-03, written from the requirement text and STD-TMR-003-03.
//!
//! @relation(LLR-TMR-003-03)
//!
//! LLR-TMR-003-03: The OxideRTOS CSCI shall enqueue xTimerReset to the timer service task and return the
//! command-queue result the FreeRTOS Kernel V11.3.3 reference describes.

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::config::configTIMER_QUEUE_LENGTH;
use oxide_rtos::{
    pdFAIL, pdFALSE, pdPASS, set_preemption, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler,
    xTaskCreate, xTaskGetTickCount, xTimerCreate, xTimerReset, xTimerStart, TimerHandle_t,
};
use std::sync::Mutex;

static TIMER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static FIRED_AT: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static RESET_CODE: AtomicI32 = AtomicI32::new(-99);
static RESET_TICK: AtomicU32 = AtomicU32::new(u32::MAX);

extern "C" fn record(_t: TimerHandle_t) {
    FIRED_AT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(xTaskGetTickCount());
}

fn reset_marks() {
    FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()).clear();
    RESET_CODE.store(-99, Ordering::SeqCst);
    RESET_TICK.store(u32::MAX, Ordering::SeqCst);
}

extern "C" fn reset_after_four(_arg: *mut c_void) {
    vTaskDelay(4);
    let timer = TIMER.load(Ordering::SeqCst) as TimerHandle_t;
    RESET_TICK.store(xTaskGetTickCount(), Ordering::SeqCst);
    RESET_CODE.store(xTimerReset(timer, 0), Ordering::SeqCst);
    vTaskDelay(16);
    vTaskEndScheduler();
}

extern "C" fn reset_dormant(_arg: *mut c_void) {
    vTaskDelay(3);
    let timer = TIMER.load(Ordering::SeqCst) as TimerHandle_t;
    RESET_TICK.store(xTaskGetTickCount(), Ordering::SeqCst);
    RESET_CODE.store(xTimerReset(timer, 0), Ordering::SeqCst);
    vTaskDelay(12);
    vTaskEndScheduler();
}

fn one_shot(period: u32) -> TimerHandle_t {
    let timer = xTimerCreate(c"t".as_ptr(), period, pdFALSE, core::ptr::null_mut(), Some(record));
    assert!(!timer.is_null());
    TIMER.store(timer, Ordering::SeqCst);
    timer
}

fn spawn(entry: extern "C" fn(*mut c_void)) {
    let code = xTaskCreate(
        Some(entry),
        c"driver".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
}

#[test]
fn reset_four_ticks_after_start_moves_expiry_to_one_period_after_reset() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    let timer = one_shot(10);
    assert_eq!(xTimerStart(timer, 0), pdPASS);
    spawn(reset_after_four);
    vTaskStartScheduler();
    assert_eq!(RESET_CODE.load(Ordering::SeqCst), pdPASS);
    let reset_tick = RESET_TICK.load(Ordering::SeqCst);
    assert_eq!(reset_tick, 4);
    assert_eq!(
        *FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()),
        vec![reset_tick + 10],
        "10 ticks after the reset, not after the start"
    );
}

#[test]
fn reset_of_dormant_timer_starts_it() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    one_shot(10);
    spawn(reset_dormant);
    vTaskStartScheduler();
    assert_eq!(RESET_CODE.load(Ordering::SeqCst), pdPASS);
    assert_eq!(
        *FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()),
        vec![RESET_TICK.load(Ordering::SeqCst) + 10]
    );
}

#[test]
fn reset_with_full_command_queue_and_no_wait_returns_fail() {
    let _guard = test_lock();
    reset_marks();
    let timer = one_shot(10);
    for _ in 0..configTIMER_QUEUE_LENGTH {
        assert_eq!(xTimerReset(timer, 0), pdPASS, "room in the command queue");
    }
    assert_eq!(xTimerReset(timer, 0), pdFAIL, "full command queue with zero wait");
}
