//! Host checks written from the text of LLR-QUEUE-007-02.
//!
//! @relation(LLR-QUEUE-007-02)

use core::ffi::c_void;
use oxide_rtos::{pdPASS, test_lock, uxQueueSpacesAvailable, xQueueCreate, xQueueSend};

#[test]
fn spaces_available_reports_two_free_slots() {
    let _guard = test_lock();
    let queue = xQueueCreate(4, 4);
    assert_eq!(uxQueueSpacesAvailable(queue), 4);
    for item in [1u32, 2] {
        assert_eq!(xQueueSend(queue, &item as *const u32 as *const c_void, 0), pdPASS);
    }
    assert_eq!(uxQueueSpacesAvailable(queue), 2);
}
