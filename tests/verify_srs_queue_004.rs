//! Host verification for SRS-QUEUE-004, written from the requirement text and STD-QUEUE-004.
//!
//! @relation(SRS-QUEUE-004)
//!
//! Requirement: The OxideRTOS CSCI shall replace the single item of a length-one queue when
//! xQueueOverwrite is called, as the FreeRTOS Kernel V11.3.3 reference describes.
//!
//! Expected results: on a length-one queue holding 1, xQueueOverwrite of 2 returns without
//! blocking and the next receive returns 2 (STD-QUEUE-004). The queue still holds one item after
//! the overwrite. On an empty length-one queue the overwrite stores the item. The requirement
//! rationale states that the CSCI applies the reference constraint against use on a longer queue;
//! the reference expresses that constraint as configASSERT, so use on a length-two queue is expected
//! to reach the assertion hook.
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

extern "C" fn task_replace(_arg: *mut c_void) {
    let queue = xQueueCreate(1, 4);
    rec(0, send(queue, 1, 0));
    let before = xTaskGetTickCount();
    let two = 2u32;
    rec(1, xQueueOverwrite(queue, &two as *const u32 as *const c_void) as i64);
    rec(2, xTaskGetTickCount().wrapping_sub(before) as i64);
    rec(3, uxQueueMessagesWaiting(queue) as i64);
    let (code, value) = receive(queue, 0);
    rec(4, code);
    rec(5, value);
    // The overwrite left one item, not two.
    rec(6, receive(queue, 0).0);
    vTaskEndScheduler();
}

extern "C" fn task_empty(_arg: *mut c_void) {
    let queue = xQueueCreate(1, 4);
    let seven = 7u32;
    rec(0, xQueueOverwrite(queue, &seven as *const u32 as *const c_void) as i64);
    let (code, value) = receive(queue, 0);
    rec(1, code);
    rec(2, value);
    vTaskEndScheduler();
}

extern "C" fn task_repeated(_arg: *mut c_void) {
    let queue = xQueueCreate(1, 4);
    for value in 10u32..15 {
        let _ = xQueueOverwrite(queue, &value as *const u32 as *const c_void);
    }
    rec(0, uxQueueMessagesWaiting(queue) as i64);
    rec(1, receive(queue, 0).1);
    vTaskEndScheduler();
}

extern "C" fn task_longer(_arg: *mut c_void) {
    let queue = xQueueCreate(2, 4);
    let before = ASSERT_HITS.load(SeqCst) as i64;
    let three = 3u32;
    let _ = xQueueOverwrite(queue, &three as *const u32 as *const c_void);
    rec(0, ASSERT_HITS.load(SeqCst) as i64 - before);
    vTaskEndScheduler();
}

#[test]
fn overwrite_replaces_the_item_without_blocking() {
    let _guard = test_lock();
    run(task_replace);
    assert_eq!(got(0), pdPASS as i64);
    assert_eq!(got(1), pdPASS as i64, "xQueueOverwrite did not return pdPASS");
    assert_eq!(got(2), 0, "xQueueOverwrite blocked");
    assert_eq!(got(3), 1, "the queue does not hold exactly one item");
    assert_eq!(got(4), pdPASS as i64);
    assert_eq!(got(5), 2, "STD-QUEUE-004: next receive is not 2");
    assert_eq!(got(6), errQUEUE_EMPTY as i64, "the replaced item is still in the queue");
}

#[test]
fn overwrite_of_an_empty_length_one_queue_stores_the_item() {
    let _guard = test_lock();
    run(task_empty);
    assert_eq!(got(0), pdPASS as i64);
    assert_eq!(got(1), pdPASS as i64);
    assert_eq!(got(2), 7);
}

#[test]
fn repeated_overwrite_keeps_only_the_last_item() {
    let _guard = test_lock();
    run(task_repeated);
    assert_eq!(got(0), 1);
    assert_eq!(got(1), 14);
}

#[test]
fn overwrite_of_a_longer_queue_reaches_the_assertion_hook() {
    let _guard = test_lock();
    set_asserts(true);
    run(task_longer);
    assert!(
        got(0) >= 1,
        "xQueueOverwrite on a length-two queue did not reach the assertion hook"
    );
}
