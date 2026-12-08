//! Host checks written from the text of LLR-QUEUE-008-01.
//!
//! @relation(LLR-QUEUE-008-01)

use core::ffi::c_void;
use oxide_rtos::{pdPASS, test_lock, uxQueueMessagesWaiting, xQueueCreate, xQueueReceive, xQueueReset, xQueueSend};

#[test]
fn reset_discards_items_and_the_handle_still_accepts_a_send() {
    let _guard = test_lock();
    let queue = xQueueCreate(2, 4);
    for item in [1u32, 2] {
        assert_eq!(xQueueSend(queue, &item as *const u32 as *const c_void, 0), pdPASS);
    }
    assert_eq!(uxQueueMessagesWaiting(queue), 2);
    assert_eq!(xQueueReset(queue), pdPASS);
    assert_eq!(uxQueueMessagesWaiting(queue), 0);
    let item = 7u32;
    assert_eq!(xQueueSend(queue, &item as *const u32 as *const c_void, 0), pdPASS);
    let mut out = 0u32;
    assert_eq!(xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, 0), pdPASS);
    assert_eq!(out, 7);
}
