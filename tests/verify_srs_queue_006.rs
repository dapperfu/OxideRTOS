//! Host verification for SRS-QUEUE-006, written from the requirement text and STD-QUEUE-006.
//!
//! @relation(SRS-QUEUE-006)
//!
//! Requirement: The OxideRTOS CSCI shall return errQUEUE_FULL when a task send times out on a full
//! queue and errQUEUE_EMPTY when a task receive or peek times out on an empty queue.
//!
//! Expected results: with a timeout of 3 ticks, a send to a full queue returns errQUEUE_FULL after
//! 3 ticks, and a receive and a peek on an empty queue return errQUEUE_EMPTY (STD-QUEUE-006). A
//! send that fits returns pdPASS. With a timeout of 0 ticks the same calls return the same codes
//! without waiting. A timed-out call leaves the queue contents unchanged.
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

fn ticks_of(call: impl FnOnce() -> i64) -> (i64, i64) {
    let before = xTaskGetTickCount();
    let code = call();
    (code, xTaskGetTickCount().wrapping_sub(before) as i64)
}

extern "C" fn task_timeouts(_arg: *mut c_void) {
    let full = xQueueCreate(1, 4);
    let empty = xQueueCreate(1, 4);
    rec(0, send(full, 5, 0));

    let (code, ticks) = ticks_of(|| send(full, 6, 3));
    rec(1, code);
    rec(2, ticks);
    let front = 6u32;
    let (code, ticks) = ticks_of(|| xQueueSendToFront(full, &front as *const u32 as *const c_void, 3) as i64);
    rec(3, code);
    rec(4, ticks);
    let (code, ticks) = ticks_of(|| receive(empty, 3).0);
    rec(5, code);
    rec(6, ticks);
    let (code, ticks) = ticks_of(|| peek(empty, 3).0);
    rec(7, code);
    rec(8, ticks);

    // Zero-tick boundary: the same results without waiting.
    let (code, ticks) = ticks_of(|| send(full, 6, 0));
    rec(9, code);
    rec(10, ticks);
    let (code, ticks) = ticks_of(|| receive(empty, 0).0);
    rec(11, code);
    rec(12, ticks);
    let (code, ticks) = ticks_of(|| peek(empty, 0).0);
    rec(13, code);
    rec(14, ticks);

    // The full queue still holds only the first item.
    rec(15, uxQueueMessagesWaiting(full) as i64);
    let (code, value) = receive(full, 0);
    rec(16, code);
    rec(17, value);
    // A send that fits returns pdPASS.
    rec(18, send(full, 9, 3));
    rec(19, peek(full, 3).0);
    rec(20, receive(full, 3).0);
    vTaskEndScheduler();
}

#[test]
fn timed_out_calls_return_the_reference_codes() {
    let _guard = test_lock();
    run(task_timeouts);
    assert_eq!(got(0), pdPASS as i64);
    assert_eq!(
        got(1),
        errQUEUE_FULL as i64,
        "send to a full queue did not return errQUEUE_FULL"
    );
    assert_eq!(got(2), 3, "send to a full queue did not wait 3 ticks");
    assert_eq!(
        got(3),
        errQUEUE_FULL as i64,
        "send to front of a full queue did not return errQUEUE_FULL"
    );
    assert_eq!(got(4), 3, "send to front of a full queue did not wait 3 ticks");
    assert_eq!(
        got(5),
        errQUEUE_EMPTY as i64,
        "receive on an empty queue did not return errQUEUE_EMPTY"
    );
    assert_eq!(got(6), 3, "receive on an empty queue did not wait 3 ticks");
    assert_eq!(
        got(7),
        errQUEUE_EMPTY as i64,
        "peek on an empty queue did not return errQUEUE_EMPTY"
    );
    assert_eq!(got(8), 3, "peek on an empty queue did not wait 3 ticks");
    assert_eq!(got(9), errQUEUE_FULL as i64);
    assert_eq!(got(10), 0, "zero-tick send waited");
    assert_eq!(got(11), errQUEUE_EMPTY as i64);
    assert_eq!(got(12), 0, "zero-tick receive waited");
    assert_eq!(got(13), errQUEUE_EMPTY as i64);
    assert_eq!(got(14), 0, "zero-tick peek waited");
    assert_eq!(got(15), 1);
    assert_eq!(got(16), pdPASS as i64);
    assert_eq!(got(17), 5, "a timed-out send changed the stored item");
    assert_eq!(got(18), pdPASS as i64, "a send that fits did not return pdPASS");
    assert_eq!(got(19), pdPASS as i64);
    assert_eq!(got(20), pdPASS as i64);
}
