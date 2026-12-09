//! Host verification for LLR-KRN-006-04, written from the requirement text and STD-KRN-006-04.
//!
//! @relation(LLR-KRN-006-04)
//!
//! LLR-KRN-006-04: When configUSE_MALLOC_FAILED_HOOK enables it, the OxideRTOS CSCI shall call the
//! malloc-failed hook when pvPortMalloc fails, as the FreeRTOS Kernel V11.3.3 reference describes.

use core::sync::atomic::Ordering::SeqCst;
use oxide_rtos::*;

#[test]
fn the_hook_runs_on_the_failing_allocation_and_not_on_successes() {
    let _guard = test_lock();
    assert_eq!(configUSE_MALLOC_FAILED_HOOK, 1);
    let mut blocks = Vec::new();
    let start = MALLOC_FAIL_HITS.load(SeqCst);
    loop {
        let before = MALLOC_FAIL_HITS.load(SeqCst);
        let block = pvPortMalloc(512);
        let after = MALLOC_FAIL_HITS.load(SeqCst);
        if block.is_null() {
            assert_eq!(after, before + 1, "failing allocation must run the hook once");
            break;
        }
        assert_eq!(after, before, "successful allocation ran the hook");
        blocks.push(block);
        assert!(blocks.len() < 10_000, "heap never ran out");
    }
    assert!(!blocks.is_empty());
    // A second failing call runs the hook again.
    assert!(pvPortMalloc(512).is_null());
    assert_eq!(MALLOC_FAIL_HITS.load(SeqCst), start + 2);
    for block in blocks {
        vPortFree(block);
    }
}
