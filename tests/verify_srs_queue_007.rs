//! Host verification for SRS-QUEUE-007, written from the requirement text and STD-QUEUE-007-01 and
//! STD-QUEUE-007-02.
//!
//! @relation(SRS-QUEUE-007)
//!
//! Requirement: The OxideRTOS CSCI shall report the number of stored items from
//! uxQueueMessagesWaiting and the number of free slots from uxQueueSpacesAvailable.
//!
//! Expected results: a queue of length 4 after two successful sends reports 2 stored items and 2
//! free slots. At every step the two counts add up to the queue length.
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

extern "C" fn task_counts(_arg: *mut c_void) {
    let queue = xQueueCreate(4, 4);
    let mut slot = 0;
    let mut record = |queue: QueueHandle_t| {
        rec(slot, uxQueueMessagesWaiting(queue) as i64);
        rec(slot + 1, uxQueueSpacesAvailable(queue) as i64);
        slot += 2;
    };
    record(queue);
    let _ = send(queue, 1, 0);
    let _ = send(queue, 2, 0);
    record(queue);
    let _ = send(queue, 3, 0);
    let _ = send(queue, 4, 0);
    record(queue);
    let _ = receive(queue, 0);
    record(queue);
    let single = xQueueCreate(1, 4);
    record(single);
    let _ = send(single, 1, 0);
    record(single);
    vTaskEndScheduler();
}

#[test]
fn stored_and_free_counts_track_the_queue() {
    let _guard = test_lock();
    run(task_counts);
    let pairs: Vec<(i64, i64)> = (0..6).map(|step| (got(2 * step), got(2 * step + 1))).collect();
    assert_eq!(pairs, vec![(0, 4), (2, 2), (4, 0), (3, 1), (0, 1), (1, 0)]);
}
