//! Host verification for SRS-SEM-004, written from the requirement text and STD-SEM-004.
//!
//! @relation(SRS-SEM-004)
//!
//! Requirement: The OxideRTOS CSCI shall count gives of a counting semaphore up to the maximum
//! given at creation and fail a give that would exceed that maximum, as the FreeRTOS Kernel V11.3.3
//! reference describes.
//!
//! Expected results: for a counting semaphore with maximum 2 and initial count 0, two gives return
//! pdPASS and the third returns the failure result; a take returns pdPASS; a take at count zero
//! blocks for the timeout (STD-SEM-004). The count holds exactly the maximum, so exactly two takes
//! succeed after the gives. A semaphore created at its maximum fails the first give.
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

extern "C" fn task_bounds(_arg: *mut c_void) {
    let sem = xSemaphoreCreateCounting(2, 0);
    rec(0, xSemaphoreGive(sem) as i64);
    rec(1, xSemaphoreGive(sem) as i64);
    rec(2, xSemaphoreGive(sem) as i64);
    rec(3, uxQueueMessagesWaiting(sem) as i64);
    rec(4, xSemaphoreTake(sem, 0) as i64);
    rec(5, xSemaphoreTake(sem, 0) as i64);
    let before = xTaskGetTickCount();
    rec(6, xSemaphoreTake(sem, 3) as i64);
    rec(7, xTaskGetTickCount().wrapping_sub(before) as i64);
    let full = xSemaphoreCreateCounting(3, 3);
    rec(8, xSemaphoreGive(full) as i64);
    vTaskEndScheduler();
}

#[test]
fn gives_count_up_to_the_maximum() {
    let _guard = test_lock();
    run(task_bounds);
    assert_eq!(got(0), pdPASS as i64, "STD-SEM-004: first give");
    assert_eq!(got(1), pdPASS as i64, "STD-SEM-004: second give");
    assert_eq!(got(2), pdFAIL as i64, "STD-SEM-004: give past the maximum did not fail");
    assert_eq!(got(3), 2, "count is not the maximum");
    assert_eq!(got(4), pdPASS as i64, "STD-SEM-004: take did not return pdPASS");
    assert_eq!(got(5), pdPASS as i64);
    assert_eq!(got(6), pdFAIL as i64, "take at count zero did not fail");
    assert_eq!(
        got(7),
        3,
        "STD-SEM-004: take at count zero did not block for the timeout"
    );
    assert_eq!(
        got(8),
        pdFAIL as i64,
        "give of a semaphore created at its maximum did not fail"
    );
}
