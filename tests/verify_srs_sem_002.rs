//! Host verification for SRS-SEM-002, written from the requirement text and STD-SEM-002.
//!
//! @relation(SRS-SEM-002)
//!
//! Requirement: The OxideRTOS CSCI shall create a binary semaphore with xSemaphoreCreateBinary in
//! the empty state, so that the first successful take waits for a give, as the FreeRTOS Kernel
//! V11.3.3 reference describes.
//!
//! Expected results: with no give before the first take and a timeout of 3 ticks, the first take
//! waits 3 ticks and returns the failure result; after one give a take returns pdPASS without
//! waiting (STD-SEM-002). A take with a timeout of 0 on the new semaphore fails at once. A
//! semaphore created before the scheduler starts is also empty.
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

extern "C" fn task_empty(_arg: *mut c_void) {
    let sem = xSemaphoreCreateBinary();
    let before = xTaskGetTickCount();
    rec(0, xSemaphoreTake(sem, 0) as i64);
    rec(1, xTaskGetTickCount().wrapping_sub(before) as i64);
    let before = xTaskGetTickCount();
    rec(2, xSemaphoreTake(sem, 3) as i64);
    rec(3, xTaskGetTickCount().wrapping_sub(before) as i64);
    rec(4, xSemaphoreGive(sem) as i64);
    let before = xTaskGetTickCount();
    rec(5, xSemaphoreTake(sem, 3) as i64);
    rec(6, xTaskGetTickCount().wrapping_sub(before) as i64);
    vTaskEndScheduler();
}

#[test]
fn first_take_waits_for_a_give() {
    let _guard = test_lock();
    run(task_empty);
    assert_eq!(
        got(0),
        pdFAIL as i64,
        "zero-wait take on a new binary semaphore succeeded"
    );
    assert_eq!(got(1), 0);
    assert_eq!(got(2), pdFAIL as i64, "STD-SEM-002: first take did not fail");
    assert_eq!(got(3), 3, "STD-SEM-002: first take did not wait 3 ticks");
    assert_eq!(got(4), pdPASS as i64);
    assert_eq!(
        got(5),
        pdPASS as i64,
        "STD-SEM-002: take after a give did not return pdPASS"
    );
    assert_eq!(got(6), 0, "STD-SEM-002: take after a give waited");
}

#[test]
fn binary_semaphore_created_before_start_is_empty() {
    let _guard = test_lock();
    let sem = xSemaphoreCreateBinary();
    assert_eq!(xSemaphoreTake(sem, 0), pdFAIL);
}
