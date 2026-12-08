//! Host verification for LLR-QUEUE-005-02, written from the requirement text and STD-QUEUE-005-02.
//!
//! @relation(LLR-QUEUE-005-02)
//!
//! Requirement: The OxideRTOS CSCI shall copy the oldest item to the caller and leave it in the
//! queue on xQueuePeek.
//!
//! Expected results: on a queue holding A then B, xQueuePeek returns A, uxQueueMessagesWaiting is
//! unchanged, and a second peek returns A (STD-QUEUE-005-02). The item peeked is still the oldest
//! item, so a later receive returns A.
#![allow(dead_code)]

use core::ffi::c_void;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicI64, Ordering::SeqCst};
use oxide_rtos::*;

const ZERO: AtomicI64 = AtomicI64::new(0);
static R: [AtomicI64; 32] = [ZERO; 32];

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

extern "C" fn task_peek(_arg: *mut c_void) {
    let queue = xQueueCreate(3, 4);
    let _ = send(queue, A, 0);
    let _ = send(queue, B, 0);
    let (code, value) = peek(queue, 0);
    rec(0, code);
    rec(1, value);
    rec(2, uxQueueMessagesWaiting(queue) as i64);
    let (code, value) = peek(queue, 0);
    rec(3, code);
    rec(4, value);
    rec(5, uxQueueMessagesWaiting(queue) as i64);
    rec(6, receive(queue, 0).1);
    rec(7, peek(queue, 0).1);
    vTaskEndScheduler();
}

#[test]
fn peek_returns_the_oldest_item_and_leaves_it() {
    let _guard = test_lock();
    run(task_peek);
    assert_eq!(got(0), pdPASS as i64);
    assert_eq!(got(1), A as i64, "STD-QUEUE-005-02: first peek did not return A");
    assert_eq!(got(2), 2, "STD-QUEUE-005-02: count changed after peek");
    assert_eq!(got(3), pdPASS as i64);
    assert_eq!(got(4), A as i64, "STD-QUEUE-005-02: second peek did not return A");
    assert_eq!(got(5), 2, "STD-QUEUE-005-02: count changed after second peek");
    assert_eq!(got(6), A as i64, "peeked item was not left as the oldest item");
    assert_eq!(got(7), B as i64);
}
