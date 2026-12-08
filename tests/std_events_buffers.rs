//! Host development checks for event groups, stream buffers, and message buffers.
//!
//! These checks are written from the Software Test Description cases STD-EVT-* and STD-BUF-*.
//! They run on the hosted x86-64 build. They do not replace the bench procedure and they are
//! not qualification evidence. Where a case uses a pin and an analyzer capture, the checks
//! record order and tick counts in atomics instead.

use core::ffi::c_void;
use core::sync::atomic::Ordering;
use oxide_rtos::{
    pvPortMalloc, test_lock, xEventGroupCreate, xEventGroupCreateStatic, xPortGetFreeHeapSize, StaticEventGroup_t,
    MALLOC_FAIL_HITS,
};

fn exhaust_heap() {
    for size in [1024usize, 64, 16, 1] {
        while !pvPortMalloc(size).is_null() {}
    }
}

/// STD-EVT-001: Event group creation
/// @relation(SRS-EVT-001)
#[test]
fn std_evt_001_event_group_creation() {
    let _guard = test_lock();
    let dynamic = xEventGroupCreate();
    assert!(!dynamic.is_null());

    let mut storage = StaticEventGroup_t { bytes: [0; 256] };
    let hooks_before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    let heap_before = xPortGetFreeHeapSize();
    let fixed = xEventGroupCreateStatic(&mut storage);
    assert!(!fixed.is_null());
    assert_eq!(fixed, &mut storage as *mut StaticEventGroup_t as *mut c_void);
    assert_eq!(xPortGetFreeHeapSize(), heap_before);
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hooks_before);
    assert_ne!(dynamic, fixed);
}

/// STD-EVT-001: Event group creation
/// @relation(SRS-EVT-001)
#[test]
fn std_evt_001_failed_dynamic_creation_returns_null() {
    let _guard = test_lock();
    exhaust_heap();
    let hooks_before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    let dynamic = xEventGroupCreate();
    assert!(dynamic.is_null());
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hooks_before + 1);

    let mut storage = StaticEventGroup_t { bytes: [0; 256] };
    let fixed = xEventGroupCreateStatic(&mut storage);
    assert!(!fixed.is_null());
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hooks_before + 1);
}
