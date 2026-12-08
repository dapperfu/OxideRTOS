//! Host verification for LLR-QUEUE-007-02, written from the requirement text and STD-QUEUE-007-02.
//!
//! @relation(LLR-QUEUE-007-02)
//!
//! Requirement: The OxideRTOS CSCI shall report the number of free slots from
//! uxQueueSpacesAvailable.
//!
//! Expected results: a queue of length 4 after two successful sends reports 2 (STD-QUEUE-007-02).
//! The count is 4 when empty, 0 when full, does not change on a failed send or a peek, and rises by
//! one on each receive.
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

extern "C" fn task_spaces(_arg: *mut c_void) {
    let queue = xQueueCreate(4, 4);
    rec(0, uxQueueSpacesAvailable(queue) as i64);
    let _ = send(queue, 1, 0);
    let _ = send(queue, 2, 0);
    rec(1, uxQueueSpacesAvailable(queue) as i64);
    let _ = send(queue, 3, 0);
    let _ = send(queue, 4, 0);
    rec(2, uxQueueSpacesAvailable(queue) as i64);
    rec(3, send(queue, 5, 0));
    rec(4, uxQueueSpacesAvailable(queue) as i64);
    let _ = peek(queue, 0);
    rec(5, uxQueueSpacesAvailable(queue) as i64);
    let _ = receive(queue, 0);
    rec(6, uxQueueSpacesAvailable(queue) as i64);
    for _ in 0..3 {
        let _ = receive(queue, 0);
    }
    rec(7, uxQueueSpacesAvailable(queue) as i64);
    vTaskEndScheduler();
}

#[test]
fn spaces_available_reports_the_free_slot_count() {
    let _guard = test_lock();
    run(task_spaces);
    assert_eq!(got(0), 4, "empty queue free slots");
    assert_eq!(got(1), 2, "STD-QUEUE-007-02: free slots after two sends is not 2");
    assert_eq!(got(2), 0, "full queue free slots");
    assert_eq!(got(3), errQUEUE_FULL as i64);
    assert_eq!(got(4), 0, "free slots changed after a failed send");
    assert_eq!(got(5), 0, "free slots changed after a peek");
    assert_eq!(got(6), 1, "free slots after one receive");
    assert_eq!(got(7), 4, "free slots after draining");
}
