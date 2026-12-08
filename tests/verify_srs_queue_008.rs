//! Host verification for SRS-QUEUE-008, written from the requirement text and STD-QUEUE-008-01 and
//! STD-QUEUE-008-02.
//!
//! @relation(SRS-QUEUE-008)
//!
//! Requirement: The OxideRTOS CSCI shall discard the items of a queue on xQueueReset and delete a
//! queue on vQueueDelete, as the FreeRTOS Kernel V11.3.3 reference describes.
//!
//! Expected results: after xQueueReset a queue that held two items reports 0 items and accepts a
//! later send with pdPASS. vQueueDelete then deletes that queue and unblocks a task blocked in
//! xQueueReceive on it; the handle is not used after the delete.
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
    rec(11, 1);
}

extern "C" fn task_reset_then_delete(_arg: *mut c_void) {
    let queue = xQueueCreate(2, 4);
    QUEUE.store(queue, SeqCst);
    let _ = send(queue, 1, 0);
    let _ = send(queue, 2, 0);
    rec(0, xQueueReset(queue) as i64);
    rec(1, uxQueueMessagesWaiting(queue) as i64);
    rec(2, send(queue, 3, 0));
    rec(3, receive(queue, 0).1);
    rec(10, 0);
    rec(11, 0);
    start(blocked_receiver, 2);
    rec(4, got(10));
    rec(5, got(11));
    vQueueDelete(queue);
    QUEUE.store(null_mut(), SeqCst);
    vTaskDelay(1);
    rec(6, got(11));
    vTaskEndScheduler();
}

#[test]
fn reset_discards_items_and_delete_releases_a_blocked_task() {
    let _guard = test_lock();
    run(task_reset_then_delete);
    assert_eq!(got(0), pdPASS as i64);
    assert_eq!(got(1), 0, "items remain after reset");
    assert_eq!(got(2), pdPASS as i64, "send after reset failed");
    assert_eq!(got(3), 3, "a discarded item was received");
    assert_eq!(got(4), 1, "receiver did not run");
    assert_eq!(got(5), 0, "receiver did not block");
    assert_eq!(got(6), 1, "vQueueDelete did not unblock the receiver");
}
