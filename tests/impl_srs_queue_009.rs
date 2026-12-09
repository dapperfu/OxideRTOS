//! Host checks written from the text of SRS-QUEUE-009.
//!
//! @relation(SRS-QUEUE-009)

use oxide_rtos::{
    pdPASS, test_lock, xQueueAddToSet, xQueueCreate, xQueueCreateSet, xQueueSelectFromSet, xQueueSend, QueueHandle_t,
};

#[test]
fn the_set_returns_the_member_that_has_data() {
    let _guard = test_lock();
    let set = xQueueCreateSet(2);
    let member = xQueueCreate(1, 4);
    let other = xQueueCreate(1, 4);
    assert_eq!(xQueueAddToSet(member, set), pdPASS);
    assert!(xQueueSelectFromSet(set, 0).is_null());
    let item = 5u32;
    assert_eq!(xQueueSend(member, (&item as *const u32).cast(), 0), pdPASS);
    let selected: QueueHandle_t = xQueueSelectFromSet(set, 0);
    assert_eq!(selected, member);
    // A queue that is not a set reports no member, even when it holds data.
    assert_eq!(xQueueSend(other, (&item as *const u32).cast(), 0), pdPASS);
    assert!(xQueueSelectFromSet(other, 0).is_null());
}
