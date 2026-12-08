//! Host verification for LLR-TMR-003-05, written from the requirement text and STD-TMR-003-05.
//!
//! @relation(LLR-TMR-003-05)
//!
//! LLR-TMR-003-05: The OxideRTOS CSCI shall enqueue xTimerDelete to the timer service task and return the
//! command-queue result the FreeRTOS Kernel V11.3.3 reference describes.

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::config::configTIMER_QUEUE_LENGTH;
use oxide_rtos::{
    pdFAIL, pdPASS, pdTRUE, set_preemption, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate,
    xTaskGetTickCount, xTimerCreate, xTimerDelete, xTimerStart, TimerHandle_t,
};
use std::sync::Mutex;

static TIMER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static FIRED_AT: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static DELETE_CODE: AtomicI32 = AtomicI32::new(-99);
static DELETE_TICK: AtomicU32 = AtomicU32::new(u32::MAX);

extern "C" fn record(_t: TimerHandle_t) {
    FIRED_AT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(xTaskGetTickCount());
}

fn reset_marks() {
    FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()).clear();
    DELETE_CODE.store(-99, Ordering::SeqCst);
    DELETE_TICK.store(u32::MAX, Ordering::SeqCst);
}

extern "C" fn delete_running(_arg: *mut c_void) {
    // Auto-reload period 3 started at tick 0: callbacks due at 3, 6, 9, ...
    vTaskDelay(4);
    let timer = TIMER.load(Ordering::SeqCst) as TimerHandle_t;
    DELETE_TICK.store(xTaskGetTickCount(), Ordering::SeqCst);
    DELETE_CODE.store(xTimerDelete(timer, 0), Ordering::SeqCst);
    // Three old periods. The handle is not used again.
    vTaskDelay(9);
    vTaskEndScheduler();
}

#[test]
fn delete_running_timer_returns_pass_and_callback_does_not_run_again() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    let timer = xTimerCreate(c"t".as_ptr(), 3, pdTRUE, core::ptr::null_mut(), Some(record));
    assert!(!timer.is_null());
    TIMER.store(timer, Ordering::SeqCst);
    assert_eq!(xTimerStart(timer, 0), pdPASS);
    let code = xTaskCreate(
        Some(delete_running),
        c"del".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(DELETE_CODE.load(Ordering::SeqCst), pdPASS);
    assert_eq!(DELETE_TICK.load(Ordering::SeqCst), 4);
    assert_eq!(
        *FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()),
        vec![3],
        "no callback after the delete"
    );
}

extern "C" fn delete_before_first_expiry(_arg: *mut c_void) {
    // Auto-reload period 3 started at tick 0: first callback due at 3. Delete at tick 1.
    vTaskDelay(1);
    let timer = TIMER.load(Ordering::SeqCst) as TimerHandle_t;
    DELETE_TICK.store(xTaskGetTickCount(), Ordering::SeqCst);
    DELETE_CODE.store(xTimerDelete(timer, 0), Ordering::SeqCst);
    vTaskDelay(9);
    vTaskEndScheduler();
}

#[test]
fn delete_before_first_expiry_returns_pass_and_callback_never_runs() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    let timer = xTimerCreate(c"t".as_ptr(), 3, pdTRUE, core::ptr::null_mut(), Some(record));
    assert!(!timer.is_null());
    TIMER.store(timer, Ordering::SeqCst);
    assert_eq!(xTimerStart(timer, 0), pdPASS);
    let code = xTaskCreate(
        Some(delete_before_first_expiry),
        c"del".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(DELETE_CODE.load(Ordering::SeqCst), pdPASS);
    assert!(
        FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()).is_empty(),
        "no callback after the delete"
    );
}

#[test]
fn delete_with_full_command_queue_and_no_wait_returns_fail() {
    let _guard = test_lock();
    reset_marks();
    let mut timers = Vec::new();
    for _ in 0..=configTIMER_QUEUE_LENGTH {
        let timer = xTimerCreate(c"t".as_ptr(), 3, pdTRUE, core::ptr::null_mut(), Some(record));
        assert!(!timer.is_null());
        timers.push(timer);
    }
    for timer in &timers[..configTIMER_QUEUE_LENGTH] {
        assert_eq!(xTimerDelete(*timer, 0), pdPASS, "room in the command queue");
    }
    assert_eq!(
        xTimerDelete(timers[configTIMER_QUEUE_LENGTH], 0),
        pdFAIL,
        "full command queue with zero wait"
    );
}
