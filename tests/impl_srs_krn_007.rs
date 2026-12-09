//! Host checks written from the text of SRS-KRN-007.
//!
//! The host has no interrupt mask, so these checks cover the kernel's own
//! critical-section state only. The idle-hook mask check is
//! covered by inspection of the marked site in src/kernel/run.rs. The mask-gap capture in STD-KRN-007 needs the target.
//!
//! @relation(SRS-KRN-007)

use core::sync::atomic::Ordering;
use oxide_rtos::{pvPortMalloc, test_lock, vPortFree, xTaskGetTickCount, MALLOC_FAIL_HITS};

#[test]
fn malloc_failed_hook_returns_with_no_kernel_section_left_open() {
    let _guard = test_lock();
    let before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    assert!(pvPortMalloc(usize::MAX / 2).is_null());
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), before + 1);
    // A kernel service after the hook completes normally.
    let block = pvPortMalloc(16);
    assert!(!block.is_null());
    vPortFree(block);
    let _ = xTaskGetTickCount();
}
