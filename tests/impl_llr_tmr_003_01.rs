//! Host checks written from the text of LLR-TMR-003-01.
//!
//! @relation(LLR-TMR-003-01)

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    pdFAIL, pdFALSE, pdPASS, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate,
    xTaskGetTickCount, xTimerCreate, xTimerStart, TimerHandle_t, ASSERT_HITS,
};

const PERIOD: u32 = 5;

static EARLY_FIRED: AtomicU32 = AtomicU32::new(u32::MAX);
static LATE_FIRED: AtomicU32 = AtomicU32::new(u32::MAX);
static LATE_STARTED: AtomicU32 = AtomicU32::new(0);
static LATE_CODE: AtomicI32 = AtomicI32::new(-1);
static LATE: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

extern "C" fn early_cb(_timer: TimerHandle_t) {
    EARLY_FIRED.store(xTaskGetTickCount(), Ordering::SeqCst);
}

extern "C" fn late_cb(_timer: TimerHandle_t) {
    LATE_FIRED.store(xTaskGetTickCount(), Ordering::SeqCst);
}

extern "C" fn starter(_arg: *mut c_void) {
    vTaskDelay(2);
    LATE_STARTED.store(xTaskGetTickCount(), Ordering::SeqCst);
    LATE_CODE.store(
        xTimerStart(LATE.load(Ordering::SeqCst) as TimerHandle_t, 0),
        Ordering::SeqCst,
    );
    vTaskDelay(3 * PERIOD);
    vTaskEndScheduler();
}

#[test]
fn starts_before_and_after_the_scheduler_fire_one_period_after_they_take_effect() {
    let _guard = test_lock();
    EARLY_FIRED.store(u32::MAX, Ordering::SeqCst);
    LATE_FIRED.store(u32::MAX, Ordering::SeqCst);
    let early = xTimerCreate(
        c"early".as_ptr(),
        PERIOD,
        pdFALSE,
        core::ptr::null_mut(),
        Some(early_cb),
    );
    let late = xTimerCreate(c"late".as_ptr(), PERIOD, pdFALSE, core::ptr::null_mut(), Some(late_cb));
    assert!(!early.is_null() && !late.is_null());
    LATE.store(late, Ordering::SeqCst);
    assert_eq!(xTimerStart(early, 0), pdPASS);
    assert_eq!(
        xTaskCreate(
            Some(starter),
            c"st".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    // The early command takes effect when the timer service task first runs, at tick 0.
    assert_eq!(EARLY_FIRED.load(Ordering::SeqCst), PERIOD);
    assert_eq!(LATE_CODE.load(Ordering::SeqCst), pdPASS);
    assert_eq!(
        LATE_FIRED.load(Ordering::SeqCst),
        LATE_STARTED.load(Ordering::SeqCst) + PERIOD
    );
}

extern "C" fn never(_timer: TimerHandle_t) {}

#[test]
fn full_command_queue_before_the_scheduler_fails_without_waiting_or_asserting() {
    let _guard = test_lock();
    let timer = xTimerCreate(c"full".as_ptr(), PERIOD, pdFALSE, core::ptr::null_mut(), Some(never));
    let mut accepted = 0;
    while xTimerStart(timer, 0) == pdPASS {
        accepted += 1;
        assert!(accepted <= 64, "command queue never filled");
    }
    assert_eq!(accepted, oxide_rtos::config::configTIMER_QUEUE_LENGTH);
    let before = ASSERT_HITS.load(Ordering::SeqCst);
    assert_eq!(xTimerStart(timer, 10), pdFAIL);
    assert_eq!(ASSERT_HITS.load(Ordering::SeqCst), before);
}
