//! Host checks written from the text of LLR-SEM-001-08.
//!
//! @relation(LLR-SEM-001-08)

use core::sync::atomic::Ordering;
use oxide_rtos::{test_lock, xSemaphoreCreateRecursiveMutexStatic, StaticQueue_t, MALLOC_FAIL_HITS};

#[test]
fn static_create_returns_a_handle_in_caller_storage_without_the_malloc_failed_hook() {
    let _guard = test_lock();
    let before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    let mut storage = StaticQueue_t { bytes: [0; 768] };
    let handle = xSemaphoreCreateRecursiveMutexStatic(&mut storage);
    assert!(!handle.is_null());
    assert_eq!(handle as usize, &raw mut storage as usize);
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), before);
}
