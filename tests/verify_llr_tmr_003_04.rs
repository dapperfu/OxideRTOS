//! Host verification for LLR-TMR-003-04, written from the requirement text and STD-TMR-003-04.
//!
//! @relation(LLR-TMR-003-04)
//!
//! LLR-TMR-003-04: The OxideRTOS CSCI shall enqueue xTimerChangePeriod to the timer service task and return
//! the command-queue result the FreeRTOS Kernel V11.3.3 reference describes.

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::config::configTIMER_QUEUE_LENGTH;
use oxide_rtos::{
    pdFAIL, pdFALSE, pdPASS, pdTRUE, set_preemption, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler,
    xTaskCreate, xTaskGetTickCount, xTimerChangePeriod, xTimerCreate, xTimerStart, TimerHandle_t,
};
use std::sync::Mutex;

static TIMER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static FIRED_AT: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static CHANGE_CODE: AtomicI32 = AtomicI32::new(-99);
static CHANGE_TICK: AtomicU32 = AtomicU32::new(u32::MAX);

extern "C" fn record(_t: TimerHandle_t) {
    FIRED_AT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(xTaskGetTickCount());
}

fn reset_marks() {
    FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()).clear();
    CHANGE_CODE.store(-99, Ordering::SeqCst);
    CHANGE_TICK.store(u32::MAX, Ordering::SeqCst);
}

extern "C" fn change_to_eight(_arg: *mut c_void) {
    // Auto-reload period 4 started at tick 0: first callback at 4.
    vTaskDelay(5);
    let timer = TIMER.load(Ordering::SeqCst) as TimerHandle_t;
    CHANGE_TICK.store(xTaskGetTickCount(), Ordering::SeqCst);
    CHANGE_CODE.store(xTimerChangePeriod(timer, 8, 0), Ordering::SeqCst);
    // Three further callbacks at 8-tick spacing.
    vTaskDelay(25);
    vTaskEndScheduler();
}

extern "C" fn change_dormant(_arg: *mut c_void) {
    vTaskDelay(2);
    let timer = TIMER.load(Ordering::SeqCst) as TimerHandle_t;
    CHANGE_TICK.store(xTaskGetTickCount(), Ordering::SeqCst);
    CHANGE_CODE.store(xTimerChangePeriod(timer, 6, 0), Ordering::SeqCst);
    vTaskDelay(10);
    vTaskEndScheduler();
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
fn change_period_returns_pass_and_later_spacing_is_new_period() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    let timer = xTimerCreate(c"t".as_ptr(), 4, pdTRUE, core::ptr::null_mut(), Some(record));
    assert!(!timer.is_null());
    TIMER.store(timer, Ordering::SeqCst);
    assert_eq!(xTimerStart(timer, 0), pdPASS);
    spawn(change_to_eight);
    vTaskStartScheduler();
    assert_eq!(CHANGE_CODE.load(Ordering::SeqCst), pdPASS);
    let fired = FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()).clone();
    assert_eq!(fired.first(), Some(&4), "first callback at the old period");
    let later: Vec<u32> = fired
        .iter()
        .copied()
        .filter(|&t| t > CHANGE_TICK.load(Ordering::SeqCst))
        .collect();
    assert!(later.len() >= 3, "three callbacks after the change: {fired:?}");
    for pair in later.windows(2) {
        assert_eq!(pair[1] - pair[0], 8, "later spacing is 8 ticks: {fired:?}");
    }
}

#[test]
fn change_period_of_dormant_timer_starts_it_with_new_period() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    let timer = xTimerCreate(c"t".as_ptr(), 20, pdFALSE, core::ptr::null_mut(), Some(record));
    assert!(!timer.is_null());
    TIMER.store(timer, Ordering::SeqCst);
    spawn(change_dormant);
    vTaskStartScheduler();
    assert_eq!(CHANGE_CODE.load(Ordering::SeqCst), pdPASS);
    assert_eq!(
        *FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()),
        vec![CHANGE_TICK.load(Ordering::SeqCst) + 6]
    );
}

#[test]
fn change_period_with_full_command_queue_and_no_wait_returns_fail() {
    let _guard = test_lock();
    reset_marks();
    let timer = xTimerCreate(c"t".as_ptr(), 4, pdFALSE, core::ptr::null_mut(), Some(record));
    assert!(!timer.is_null());
    for _ in 0..configTIMER_QUEUE_LENGTH {
        assert_eq!(xTimerChangePeriod(timer, 8, 0), pdPASS, "room in the command queue");
    }
    assert_eq!(
        xTimerChangePeriod(timer, 8, 0),
        pdFAIL,
        "full command queue with zero wait"
    );
    let _ = pdFALSE;
}
