//! Host verification for SRS-SEM-003, written from the requirement text and STD-SEM-003.
//!
//! @relation(SRS-SEM-003)
//!
//! Requirement: The OxideRTOS CSCI shall acquire a semaphore or mutex with xSemaphoreTake, blocking
//! up to the supplied tick count, and release it with xSemaphoreGive.
//!
//! Expected results: a task that takes a binary semaphore with a timeout of 10 stays blocked until
//! another task gives, then its take returns pdPASS (STD-SEM-003). A give of a binary semaphore
//! that is already available returns the failure result and leaves the semaphore available
//! (STD-SEM-003). A take with no give returns the failure result after the supplied 10 ticks. A
//! mutex is acquired with xSemaphoreTake and released with xSemaphoreGive.
#![allow(dead_code)]

use core::ffi::c_void;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicI64, Ordering::SeqCst};
use oxide_rtos::*;

static R: [AtomicI64; 32] = [const { AtomicI64::new(0) }; 32];

fn rec(slot: usize, value: i64) {
    R[slot].store(value, SeqCst);
}

fn got(slot: usize) -> i64 {
    R[slot].load(SeqCst)
}

fn clear() {
    for slot in &R {
        slot.store(-99, SeqCst);
    }
}

fn start(entry: extern "C" fn(*mut c_void), priority: UBaseType_t) {
    let code = xTaskCreate(Some(entry), c"verify".as_ptr(), 4096, null_mut(), priority, null_mut());
    assert_eq!(code, pdPASS);
}

fn send(queue: QueueHandle_t, value: u32, wait: TickType_t) -> i64 {
    xQueueSend(queue, &value as *const u32 as *const c_void, wait) as i64
}

fn receive(queue: QueueHandle_t, wait: TickType_t) -> (i64, i64) {
    let mut out = 0xDEAD_BEEFu32;
    let code = xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, wait) as i64;
    (code, out as i64)
}

fn peek(queue: QueueHandle_t, wait: TickType_t) -> (i64, i64) {
    let mut out = 0xDEAD_BEEFu32;
    let code = xQueuePeek(queue, &mut out as *mut u32 as *mut c_void, wait) as i64;
    (code, out as i64)
}

fn run(entry: extern "C" fn(*mut c_void)) {
    clear();
    start(entry, 1);
    vTaskStartScheduler();
}

use core::sync::atomic::AtomicPtr;

static SEM: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

extern "C" fn taker(_arg: *mut c_void) {
    let sem = SEM.load(SeqCst) as SemaphoreHandle_t;
    rec(10, 1);
    let before = xTaskGetTickCount();
    let code = xSemaphoreTake(sem, 10);
    rec(12, xTaskGetTickCount().wrapping_sub(before) as i64);
    rec(11, code as i64);
}

extern "C" fn giver(_arg: *mut c_void) {
    let sem = xSemaphoreCreateBinary();
    SEM.store(sem, SeqCst);
    rec(10, 0);
    rec(11, -1);
    start(taker, 2);
    rec(0, got(10));
    rec(1, got(11));
    rec(2, xSemaphoreGive(sem) as i64);
    vTaskDelay(1);
    // The extra give while the semaphore is available.
    rec(3, xSemaphoreGive(sem) as i64);
    rec(4, xSemaphoreGive(sem) as i64);
    rec(5, xSemaphoreTake(sem, 0) as i64);
    rec(6, xSemaphoreTake(sem, 0) as i64);
    vTaskEndScheduler();
}

extern "C" fn timeout_and_mutex(_arg: *mut c_void) {
    let sem = xSemaphoreCreateBinary();
    let before = xTaskGetTickCount();
    rec(0, xSemaphoreTake(sem, 10) as i64);
    rec(1, xTaskGetTickCount().wrapping_sub(before) as i64);
    let mutex = xSemaphoreCreateMutex();
    rec(2, xSemaphoreTake(mutex, 10) as i64);
    rec(3, xSemaphoreGive(mutex) as i64);
    rec(4, xSemaphoreTake(mutex, 0) as i64);
    rec(5, xSemaphoreGive(mutex) as i64);
    vTaskEndScheduler();
}

#[test]
fn blocked_take_completes_on_a_give() {
    let _guard = test_lock();
    run(giver);
    assert_eq!(got(0), 1, "taker did not run");
    assert_eq!(got(1), -1, "STD-SEM-003: taker did not block before the give");
    assert_eq!(got(2), pdPASS as i64, "give did not return pdPASS");
    assert_eq!(
        got(11),
        pdPASS as i64,
        "STD-SEM-003: blocked take did not return pdPASS"
    );
    assert!(
        got(12) < 10,
        "the take waited for its whole timeout instead of the give"
    );
    assert_eq!(got(3), pdPASS as i64, "give of the empty semaphore failed");
    assert_eq!(
        got(4),
        pdFAIL as i64,
        "STD-SEM-003: give of an available binary semaphore did not fail"
    );
    assert_eq!(got(5), pdPASS as i64, "STD-SEM-003: semaphore not left available");
    assert_eq!(got(6), pdFAIL as i64, "the extra give was counted");
}

#[test]
fn take_times_out_and_mutex_is_taken_and_given() {
    let _guard = test_lock();
    run(timeout_and_mutex);
    assert_eq!(got(0), pdFAIL as i64, "take with no give did not fail");
    assert_eq!(got(1), 10, "take did not block for the supplied 10 ticks");
    assert_eq!(got(2), pdPASS as i64);
    assert_eq!(got(3), pdPASS as i64);
    assert_eq!(got(4), pdPASS as i64);
    assert_eq!(got(5), pdPASS as i64);
}
