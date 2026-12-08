//! Host verification for SRS-QUEUE-005, written from the requirement text and STD-QUEUE-005-01 and
//! STD-QUEUE-005-02.
//!
//! @relation(SRS-QUEUE-005)
//!
//! Requirement: The OxideRTOS CSCI shall copy the oldest item to the caller, removing it on
//! xQueueReceive and leaving it in place on xQueuePeek.
//!
//! Expected results: on a queue holding A then B, xQueuePeek returns A with the count unchanged,
//! then xQueueReceive returns A with the count one less, then xQueuePeek returns B.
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

extern "C" fn task_both(_arg: *mut c_void) {
    let queue = xQueueCreate(2, 4);
    let _ = send(queue, A, 0);
    let _ = send(queue, B, 0);
    let (code, value) = peek(queue, 0);
    rec(0, code);
    rec(1, value);
    rec(2, uxQueueMessagesWaiting(queue) as i64);
    let (code, value) = receive(queue, 0);
    rec(3, code);
    rec(4, value);
    rec(5, uxQueueMessagesWaiting(queue) as i64);
    let (code, value) = peek(queue, 0);
    rec(6, code);
    rec(7, value);
    rec(8, uxQueueMessagesWaiting(queue) as i64);
    vTaskEndScheduler();
}

#[test]
fn peek_leaves_and_receive_removes_the_oldest_item() {
    let _guard = test_lock();
    run(task_both);
    assert_eq!(got(0), pdPASS as i64);
    assert_eq!(got(1), A as i64);
    assert_eq!(got(2), 2);
    assert_eq!(got(3), pdPASS as i64);
    assert_eq!(got(4), A as i64);
    assert_eq!(got(5), 1);
    assert_eq!(got(6), pdPASS as i64);
    assert_eq!(got(7), B as i64);
    assert_eq!(got(8), 1);
}
