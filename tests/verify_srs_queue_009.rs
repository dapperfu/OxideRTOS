//! Host verification for SRS-QUEUE-009, written from the requirement text and STD-QUEUE-009.
//!
//! @relation(SRS-QUEUE-009)
//!
//! Requirement: The OxideRTOS CSCI shall make a queue set readable from xQueueSelectFromSet when
//! any member queue or semaphore contains data, as the FreeRTOS Kernel V11.3.3 reference describes.
//!
//! Expected results: after a send to a member queue, xQueueSelectFromSet returns that member;
//! passing a queue that is not a set does not return a member handle (STD-QUEUE-009). A member
//! semaphore that is given is returned in the same way. A set with no member holding data returns
//! no member after the timeout. The call form is the V11.3.3 reference form,
//! `QueueSetMemberHandle_t xQueueSelectFromSet(QueueSetHandle_t, TickType_t)`.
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

extern "C" fn task_set(_arg: *mut c_void) {
    let set = xQueueCreateSet(2);
    let member = xQueueCreate(1, 4);
    let sem = xSemaphoreCreateBinary();
    let other = xQueueCreate(1, 4);
    rec(0, xQueueAddToSet(member, set) as i64);
    rec(1, xQueueAddToSet(sem, set) as i64);

    // No member holds data: no member is selected after the timeout.
    let before = xTaskGetTickCount();
    let none: QueueHandle_t = xQueueSelectFromSet(set, 2);
    rec(2, none.is_null() as i64);
    rec(3, xTaskGetTickCount().wrapping_sub(before) as i64);

    let _ = send(member, 41, 0);
    let selected: QueueHandle_t = xQueueSelectFromSet(set, 0);
    rec(4, (selected == member) as i64);
    rec(5, receive(member, 0).1);

    let _ = xSemaphoreGive(sem);
    let selected: QueueHandle_t = xQueueSelectFromSet(set, 0);
    rec(6, (selected == sem) as i64);
    rec(7, xSemaphoreTake(sem, 0) as i64);

    // A queue that is not a set is not reported as a selected member.
    let _ = send(other, 5, 0);
    let asserts = ASSERT_HITS.load(SeqCst) as i64;
    let rejected: QueueHandle_t = xQueueSelectFromSet(other, 0);
    rec(8, (rejected.is_null() || rejected != other) as i64);
    rec(9, (!rejected.is_null() && rejected != other) as i64);
    rec(10, ASSERT_HITS.load(SeqCst) as i64 - asserts);
    vTaskEndScheduler();
}

#[test]
fn set_selects_the_member_that_holds_data() {
    let _guard = test_lock();
    run(task_set);
    assert_eq!(got(0), pdPASS as i64);
    assert_eq!(got(1), pdPASS as i64);
    assert_eq!(got(2), 1, "a set with no data returned a member");
    assert_eq!(got(3), 2, "select on an empty set did not wait for the timeout");
    assert_eq!(got(4), 1, "STD-QUEUE-009: select did not return the member queue");
    assert_eq!(got(5), 41);
    assert_eq!(got(6), 1, "select did not return the member semaphore");
    assert_eq!(got(7), pdPASS as i64);
    assert_eq!(
        got(8),
        1,
        "STD-QUEUE-009: a queue that is not a set was reported as selected"
    );
    assert_eq!(got(9), 0, "a queue that is not a set returned some other handle");
}
