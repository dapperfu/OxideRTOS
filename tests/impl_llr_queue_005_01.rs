//! Host checks written from the text of LLR-QUEUE-005-01.
//!
//! @relation(LLR-QUEUE-005-01)

use core::ffi::c_void;
use oxide_rtos::{pdPASS, test_lock, uxQueueMessagesWaiting, xQueueCreate, xQueueReceive, xQueueSend};

#[test]
fn receive_copies_the_oldest_item_and_removes_it() {
    let _guard = test_lock();
    let queue = xQueueCreate(4, 4);
    let a = 0xAu32;
    let b = 0xBu32;
    assert_eq!(xQueueSend(queue, &a as *const u32 as *const c_void, 0), pdPASS);
    assert_eq!(xQueueSend(queue, &b as *const u32 as *const c_void, 0), pdPASS);
    let before = uxQueueMessagesWaiting(queue);
    let mut out = 0u32;
    assert_eq!(xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, 0), pdPASS);
    assert_eq!(out, a);
    assert_eq!(uxQueueMessagesWaiting(queue), before - 1);
    assert_eq!(xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, 0), pdPASS);
    assert_eq!(out, b);
}
