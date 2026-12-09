//! Host verification for LLR-QUEUE-005-01, written from the requirement text and STD-QUEUE-005-01.
//!
//! @relation(LLR-QUEUE-005-01)
//!
//! Requirement: The OxideRTOS CSCI shall copy the oldest item to the caller and remove it on
//! xQueueReceive.
//!
//! Expected results: on a queue holding A then B, xQueueReceive returns A and
//! uxQueueMessagesWaiting decreases by one (STD-QUEUE-005-01). The next receive returns B, and
//! a receive on the drained queue does not return an item.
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

const A: u32 = 0xA;
const B: u32 = 0xB;

extern "C" fn task_receive(_arg: *mut c_void) {
    let queue = xQueueCreate(3, 4);
    let _ = send(queue, A, 0);
    let _ = send(queue, B, 0);
    rec(0, uxQueueMessagesWaiting(queue) as i64);
    let (code, value) = receive(queue, 0);
    rec(1, code);
    rec(2, value);
    rec(3, uxQueueMessagesWaiting(queue) as i64);
    let (code, value) = receive(queue, 0);
    rec(4, code);
    rec(5, value);
    rec(6, uxQueueMessagesWaiting(queue) as i64);
    rec(7, receive(queue, 0).0);
    vTaskEndScheduler();
}

#[test]
fn receive_returns_and_removes_the_oldest_item() {
    let _guard = test_lock();
    run(task_receive);
    assert_eq!(got(0), 2);
    assert_eq!(got(1), pdPASS as i64);
    assert_eq!(got(2), A as i64, "STD-QUEUE-005-01: receive did not return A");
    assert_eq!(got(3), 1, "STD-QUEUE-005-01: count did not decrease by one");
    assert_eq!(got(4), pdPASS as i64);
    assert_eq!(got(5), B as i64, "second receive did not return B");
    assert_eq!(got(6), 0);
    assert_eq!(
        got(7),
        errQUEUE_EMPTY as i64,
        "receive on a drained queue returned an item"
    );
}
