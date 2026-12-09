//! Host verification for LLR-QUEUE-003-01, written from the requirement text and STD-QUEUE-003-01.
//!
//! @relation(LLR-QUEUE-003-01)
//!
//! Requirement: The OxideRTOS CSCI shall append an item for xQueueSend and xQueueSendToBack.
//!
//! Expected results: on an empty queue, item A sent by xQueueSend and item B sent by
//! xQueueSendToBack are received A then B (STD-QUEUE-003-01). Each service appends behind items
//! already stored, in either order of use.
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
const C: u32 = 0xC;
const D: u32 = 0xD;

fn send_to_back(queue: QueueHandle_t, value: u32) -> i64 {
    xQueueSendToBack(queue, &value as *const u32 as *const c_void, 0) as i64
}

extern "C" fn task_order(_arg: *mut c_void) {
    let queue = xQueueCreate(4, 4);
    rec(0, send(queue, A, 0));
    rec(1, send_to_back(queue, B));
    rec(2, send_to_back(queue, C));
    rec(3, send(queue, D, 0));
    for slot in 0..4 {
        let (code, value) = receive(queue, 0);
        rec(4 + 2 * slot, code);
        rec(5 + 2 * slot, value);
    }
    vTaskEndScheduler();
}

#[test]
fn send_and_send_to_back_append_in_order() {
    let _guard = test_lock();
    run(task_order);
    for slot in 0..4 {
        assert_eq!(got(slot), pdPASS as i64, "send {slot} failed");
    }
    let order: Vec<i64> = (0..4).map(|slot| got(5 + 2 * slot)).collect();
    for slot in 0..4 {
        assert_eq!(got(4 + 2 * slot), pdPASS as i64, "receive {slot} failed");
    }
    assert_eq!(
        order,
        vec![A as i64, B as i64, C as i64, D as i64],
        "STD-QUEUE-003-01 order is not A then B"
    );
}
