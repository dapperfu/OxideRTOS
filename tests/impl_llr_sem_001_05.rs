//! Host checks written from the text of LLR-SEM-001-05.
//!
//! @relation(LLR-SEM-001-05)

use oxide_rtos::{test_lock, xSemaphoreCreateMutex};

#[test]
fn create_returns_a_non_null_handle() {
    let _guard = test_lock();
    let handle = xSemaphoreCreateMutex();
    assert!(!handle.is_null());
}
