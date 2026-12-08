//! Host checks written from the text of LLR-SEM-001-03.
//!
//! @relation(LLR-SEM-001-03)

use oxide_rtos::{test_lock, xSemaphoreCreateCounting};

#[test]
fn create_returns_a_non_null_handle() {
    let _guard = test_lock();
    let handle = xSemaphoreCreateCounting(3, 1);
    assert!(!handle.is_null());
}
