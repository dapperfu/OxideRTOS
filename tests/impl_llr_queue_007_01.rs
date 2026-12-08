//! Host checks written from the text of LLR-QUEUE-007-01.
//!
//! @relation(LLR-QUEUE-007-01)

use core::ffi::c_void;
use oxide_rtos::{pdPASS, test_lock, uxQueueMessagesWaiting, xQueueCreate, xQueueSend};

#[test]
fn messages_waiting_reports_two_stored_items() {
    let _guard = test_lock();
    let queue = xQueueCreate(4, 4);
    assert_eq!(uxQueueMessagesWaiting(queue), 0);
    for item in [1u32, 2] {
        assert_eq!(xQueueSend(queue, &item as *const u32 as *const c_void, 0), pdPASS);
    }
    assert_eq!(uxQueueMessagesWaiting(queue), 2);
}
