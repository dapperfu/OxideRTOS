//! Host checks written from the text of SRS-QUEUE-001.
//!
//! @relation(SRS-QUEUE-001)

use oxide_rtos::{test_lock, xQueueCreateStatic, StaticQueue_t};

#[test]
fn static_creation_returns_null_for_storage_with_a_zero_item_size() {
    let _guard = test_lock();
    let mut object = StaticQueue_t { bytes: [0; 768] };
    let mut buf = [0u8; 8];
    assert!(xQueueCreateStatic(2, 0, buf.as_mut_ptr(), &mut object).is_null());
    let mut object = StaticQueue_t { bytes: [0; 768] };
    assert!(!xQueueCreateStatic(2, 0, core::ptr::null_mut(), &mut object).is_null());
    let mut object = StaticQueue_t { bytes: [0; 768] };
    assert!(!xQueueCreateStatic(2, 4, buf.as_mut_ptr(), &mut object).is_null());
}
