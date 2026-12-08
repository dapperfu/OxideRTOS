//! Host checks written from the text of LLR-SEM-001-01.
//!
//! @relation(LLR-SEM-001-01)

use oxide_rtos::{test_lock, xSemaphoreCreateBinary};

#[test]
fn create_returns_a_non_null_handle() {
    let _guard = test_lock();
    let handle = xSemaphoreCreateBinary();
    assert!(!handle.is_null());
}
