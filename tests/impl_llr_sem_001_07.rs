//! Host checks written from the text of LLR-SEM-001-07.
//!
//! @relation(LLR-SEM-001-07)

use oxide_rtos::{test_lock, xSemaphoreCreateRecursiveMutex};

#[test]
fn create_returns_a_non_null_handle() {
    let _guard = test_lock();
    let handle = xSemaphoreCreateRecursiveMutex();
    assert!(!handle.is_null());
}
