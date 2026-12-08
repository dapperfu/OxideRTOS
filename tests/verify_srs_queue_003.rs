//! Host verification for SRS-QUEUE-003, written from the requirement text and STD-QUEUE-003-01 and
//! STD-QUEUE-003-02.
//!
//! @relation(SRS-QUEUE-003)
//!
//! Requirement: The OxideRTOS CSCI shall append an item for xQueueSend and xQueueSendToBack and
//! place an item sent with xQueueSendToFront so that it is the next item received.
//!
//! Expected results: xQueueSend and xQueueSendToBack append (A then B), and an item sent with
//! xQueueSendToFront is the next item received, with the appended items following in order.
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
const C: u32 = 0xC;

extern "C" fn task_mixed(_arg: *mut c_void) {
    let queue = xQueueCreate(3, 4);
    rec(0, send(queue, A, 0));
    rec(1, xQueueSendToBack(queue, &B as *const u32 as *const c_void, 0) as i64);
    rec(2, xQueueSendToFront(queue, &C as *const u32 as *const c_void, 0) as i64);
    for slot in 0..3 {
        let (code, value) = receive(queue, 0);
        rec(3 + 2 * slot, code);
        rec(4 + 2 * slot, value);
    }
    vTaskEndScheduler();
}

#[test]
fn back_sends_append_and_front_send_is_received_next() {
    let _guard = test_lock();
    run(task_mixed);
    for slot in 0..3 {
        assert_eq!(got(slot), pdPASS as i64, "send {slot} failed");
        assert_eq!(got(3 + 2 * slot), pdPASS as i64, "receive {slot} failed");
    }
    let order: Vec<i64> = (0..3).map(|slot| got(4 + 2 * slot)).collect();
    assert_eq!(order, vec![C as i64, A as i64, B as i64]);
}
