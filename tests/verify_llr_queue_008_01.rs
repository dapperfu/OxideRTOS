//! Host verification for LLR-QUEUE-008-01, written from the requirement text and STD-QUEUE-008-01.
//!
//! @relation(LLR-QUEUE-008-01)
//!
//! Requirement: The OxideRTOS CSCI shall discard the items of a queue on xQueueReset, as the
//! FreeRTOS Kernel V11.3.3 reference describes.
//!
//! Expected results: on a queue that holds two items, after xQueueReset uxQueueMessagesWaiting is 0
//! and a later send returns pdPASS (STD-QUEUE-008-01). The discarded items are not received, the
//! full length is free again, and the reference result of xQueueReset is pdPASS. The reference
//! unblocks a task waiting to send to the queue when the reset makes space.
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

static QUEUE: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

extern "C" fn task_reset(_arg: *mut c_void) {
    let queue = xQueueCreate(3, 4);
    let _ = send(queue, 1, 0);
    let _ = send(queue, 2, 0);
    rec(0, xQueueReset(queue) as i64);
    rec(1, uxQueueMessagesWaiting(queue) as i64);
    rec(2, uxQueueSpacesAvailable(queue) as i64);
    rec(3, receive(queue, 0).0);
    rec(4, send(queue, 3, 0));
    let (code, value) = receive(queue, 0);
    rec(5, code);
    rec(6, value);
    vTaskEndScheduler();
}

extern "C" fn blocked_sender(_arg: *mut c_void) {
    let queue = QUEUE.load(SeqCst) as QueueHandle_t;
    rec(10, 1);
    let code = send(queue, 77, portMAX_DELAY);
    rec(11, code);
}

extern "C" fn resetter(_arg: *mut c_void) {
    let queue = xQueueCreate(1, 4);
    QUEUE.store(queue, SeqCst);
    let _ = send(queue, 1, 0);
    rec(11, -1);
    start(blocked_sender, 2);
    // The higher-priority sender ran and is now blocked on the full queue.
    rec(0, got(10));
    rec(1, got(11));
    rec(2, xQueueReset(queue) as i64);
    // The reset made space; the sender is unblocked and completes its send.
    vTaskDelay(1);
    rec(3, got(11));
    let (code, value) = receive(queue, 0);
    rec(4, code);
    rec(5, value);
    vTaskEndScheduler();
}

#[test]
fn reset_discards_the_items_and_keeps_the_queue() {
    let _guard = test_lock();
    run(task_reset);
    assert_eq!(got(0), pdPASS as i64, "xQueueReset did not return pdPASS");
    assert_eq!(got(1), 0, "STD-QUEUE-008-01: items remain after reset");
    assert_eq!(got(2), 3, "free slots after reset are not the queue length");
    assert_eq!(got(3), errQUEUE_EMPTY as i64, "a discarded item was received");
    assert_eq!(
        got(4),
        pdPASS as i64,
        "STD-QUEUE-008-01: later send did not return pdPASS"
    );
    assert_eq!(got(5), pdPASS as i64);
    assert_eq!(got(6), 3);
}

#[test]
fn reset_of_a_full_queue_unblocks_a_waiting_sender() {
    let _guard = test_lock();
    run(resetter);
    assert_eq!(got(0), 1, "sender did not run");
    assert_eq!(got(1), -1, "sender did not block on the full queue");
    assert_eq!(got(2), pdPASS as i64);
    assert_eq!(got(3), pdPASS as i64, "sender was not unblocked by the reset");
    assert_eq!(got(4), pdPASS as i64);
    assert_eq!(got(5), 77, "queue does not hold the sender's item after the reset");
}
