//! Host verification for SRS-SEM-006, written from the requirement text and STD-SEM-006.
//!
//! @relation(SRS-SEM-006)
//!
//! Requirement: The OxideRTOS CSCI shall count nested takes of a recursive mutex by its owner and
//! release that mutex only when the same number of recursive gives has been performed.
//!
//! Expected results: the owner takes the recursive mutex twice; after one recursive give another
//! task is still blocked, and after the second give the other task takes it; a non-owner take
//! returns the failure result (STD-SEM-006). A recursive give beyond the number of takes is not
//! accepted.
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

static MUTEX: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

extern "C" fn contender(_arg: *mut c_void) {
    let mutex = MUTEX.load(SeqCst) as SemaphoreHandle_t;
    rec(10, xSemaphoreTakeRecursive(mutex, 0) as i64);
    rec(11, 0);
    let code = xSemaphoreTakeRecursive(mutex, portMAX_DELAY);
    rec(12, code as i64);
    rec(11, 1);
    let _ = xSemaphoreGiveRecursive(mutex);
}

extern "C" fn owner(_arg: *mut c_void) {
    let mutex = xSemaphoreCreateRecursiveMutex();
    MUTEX.store(mutex, SeqCst);
    rec(11, -1);
    rec(0, xSemaphoreTakeRecursive(mutex, 0) as i64);
    rec(1, xSemaphoreTakeRecursive(mutex, 0) as i64);
    start(contender, 2);
    rec(2, got(11));
    rec(3, xSemaphoreGiveRecursive(mutex) as i64);
    vTaskDelay(1);
    rec(4, got(11));
    rec(5, xSemaphoreGiveRecursive(mutex) as i64);
    vTaskDelay(1);
    rec(6, got(11));
    vTaskEndScheduler();
}

extern "C" fn extra_give(_arg: *mut c_void) {
    let mutex = xSemaphoreCreateRecursiveMutex();
    rec(0, xSemaphoreTakeRecursive(mutex, 0) as i64);
    rec(1, xSemaphoreGiveRecursive(mutex) as i64);
    rec(2, xSemaphoreGiveRecursive(mutex) as i64);
    vTaskEndScheduler();
}

#[test]
fn mutex_is_released_when_gives_match_takes() {
    let _guard = test_lock();
    run(owner);
    assert_eq!(got(0), pdPASS as i64);
    assert_eq!(got(1), pdPASS as i64, "nested take by the owner failed");
    assert_eq!(got(10), pdFAIL as i64, "STD-SEM-006: non-owner take did not fail");
    assert_eq!(got(2), 0, "contender did not block");
    assert_eq!(got(3), pdPASS as i64);
    assert_eq!(
        got(4),
        0,
        "STD-SEM-006: contender acquired the mutex after one of two gives"
    );
    assert_eq!(got(5), pdPASS as i64);
    assert_eq!(
        got(6),
        1,
        "STD-SEM-006: contender did not acquire the mutex after the second give"
    );
    assert_eq!(got(12), pdPASS as i64);
}

#[test]
fn give_beyond_the_take_count_is_rejected() {
    let _guard = test_lock();
    run(extra_give);
    assert_eq!(got(0), pdPASS as i64);
    assert_eq!(got(1), pdPASS as i64);
    assert_eq!(got(2), pdFAIL as i64, "a recursive give beyond the takes was accepted");
}
