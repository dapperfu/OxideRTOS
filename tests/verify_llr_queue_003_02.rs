//! Host verification for LLR-QUEUE-003-02, written from the requirement text and STD-QUEUE-003-02.
//!
//! @relation(LLR-QUEUE-003-02)
//!
//! Requirement: The OxideRTOS CSCI shall place an item sent with xQueueSendToFront so that it is
//! the next item received.
//!
//! Expected results: on an empty queue, item A sent to the back and then item B sent with
//! xQueueSendToFront makes B the first item received (STD-QUEUE-003-02). STD-QUEUE-003-02 names
//! xQueueSendToBack for item A; xQueueSend is used here because the parent SRS-QUEUE-003 rationale
//! states that xQueueSend is the same operation as xQueueSendToBack. Each later send to the front
//! becomes the next item received, and the earlier items keep their order behind it.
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
const D: u32 = 0xD;

fn send_to_front(queue: QueueHandle_t, value: u32) -> i64 {
    xQueueSendToFront(queue, &value as *const u32 as *const c_void, 0) as i64
}

extern "C" fn task_front(_arg: *mut c_void) {
    let queue = xQueueCreate(4, 4);
    rec(0, send(queue, A, 0));
    rec(1, send_to_front(queue, B));
    let (code, value) = receive(queue, 0);
    rec(2, code);
    rec(3, value);
    vTaskEndScheduler();
}

extern "C" fn task_repeated(_arg: *mut c_void) {
    let queue = xQueueCreate(4, 4);
    rec(0, send(queue, A, 0));
    rec(1, send(queue, B, 0));
    rec(2, send_to_front(queue, C));
    // Fill the last slot from the front: the queue is full and D is next.
    rec(3, send_to_front(queue, D));
    for slot in 0..4 {
        let (code, value) = receive(queue, 0);
        rec(4 + 2 * slot, code);
        rec(5 + 2 * slot, value);
    }
    vTaskEndScheduler();
}

extern "C" fn task_empty(_arg: *mut c_void) {
    let queue = xQueueCreate(2, 4);
    rec(0, send_to_front(queue, B));
    let (code, value) = receive(queue, 0);
    rec(1, code);
    rec(2, value);
    vTaskEndScheduler();
}

#[test]
fn send_to_front_is_the_next_item_received() {
    let _guard = test_lock();
    run(task_front);
    assert_eq!(got(0), pdPASS as i64);
    assert_eq!(got(1), pdPASS as i64);
    assert_eq!(got(2), pdPASS as i64);
    assert_eq!(got(3), B as i64, "STD-QUEUE-003-02: first receive is not B");
}

#[test]
fn each_send_to_front_goes_ahead_of_stored_items() {
    let _guard = test_lock();
    run(task_repeated);
    for slot in 0..4 {
        assert_eq!(got(slot), pdPASS as i64, "send {slot} failed");
        assert_eq!(got(4 + 2 * slot), pdPASS as i64, "receive {slot} failed");
    }
    let order: Vec<i64> = (0..4).map(|slot| got(5 + 2 * slot)).collect();
    assert_eq!(order, vec![D as i64, C as i64, A as i64, B as i64]);
}

#[test]
fn send_to_front_on_an_empty_queue_is_received_next() {
    let _guard = test_lock();
    run(task_empty);
    assert_eq!(got(0), pdPASS as i64);
    assert_eq!(got(1), pdPASS as i64);
    assert_eq!(got(2), B as i64);
}
