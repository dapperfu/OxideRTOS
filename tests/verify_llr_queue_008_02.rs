//! Host verification for LLR-QUEUE-008-02, written from the requirement text and STD-QUEUE-008-02.
//!
//! @relation(LLR-QUEUE-008-02)
//!
//! Requirement: The OxideRTOS CSCI shall delete a queue on vQueueDelete, as the FreeRTOS Kernel
//! V11.3.3 reference describes.
//!
//! Expected results: with a task blocked in xQueueReceive on the queue, vQueueDelete unblocks that
//! task, and the test does not use the handle after the delete (STD-QUEUE-008-02). Deleting a queue
//! with no blocked task returns to the caller, and deleting a statically created queue returns to
//! the caller.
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

use core::sync::atomic::AtomicPtr;

static QUEUE: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

extern "C" fn blocked_receiver(_arg: *mut c_void) {
    let queue = QUEUE.load(SeqCst) as QueueHandle_t;
    rec(10, 1);
    let mut out = 0u32;
    let _ = xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, portMAX_DELAY);
    // Reaching this line means the task left the receive.
    rec(11, 1);
}

extern "C" fn deleter(_arg: *mut c_void) {
    let queue = xQueueCreate(1, 4);
    QUEUE.store(queue, SeqCst);
    rec(10, 0);
    rec(11, 0);
    start(blocked_receiver, 2);
    rec(0, got(10));
    rec(1, got(11));
    vQueueDelete(queue);
    QUEUE.store(null_mut(), SeqCst);
    // Give the unblocked task a chance to run if it is not already running.
    vTaskDelay(1);
    rec(2, got(11));
    vTaskEndScheduler();
}

extern "C" fn plain_delete(_arg: *mut c_void) {
    let queue = xQueueCreate(2, 4);
    let _ = send(queue, 1, 0);
    vQueueDelete(queue);
    rec(0, 1);
    let mut storage = [0u8; 8];
    let mut object = StaticQueue_t { bytes: [0; 768] };
    let fixed = xQueueCreateStatic(2, 4, storage.as_mut_ptr(), &mut object);
    vQueueDelete(fixed);
    rec(1, 1);
    vTaskEndScheduler();
}

#[test]
fn delete_unblocks_a_task_blocked_in_receive() {
    let _guard = test_lock();
    run(deleter);
    assert_eq!(got(0), 1, "receiver did not run");
    assert_eq!(got(1), 0, "receiver did not block on the empty queue");
    assert_eq!(got(2), 1, "STD-QUEUE-008-02: vQueueDelete did not unblock the receiver");
}

#[test]
fn delete_of_dynamic_and_static_queues_returns() {
    let _guard = test_lock();
    run(plain_delete);
    assert_eq!(got(0), 1);
    assert_eq!(got(1), 1);
}
