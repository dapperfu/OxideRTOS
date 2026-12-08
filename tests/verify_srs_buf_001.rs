//! Host verification for SRS-BUF-001, written from the requirement text and STD-BUF-001.
//!
//! @relation(SRS-BUF-001)
//!
//! SRS-BUF-001: The OxideRTOS CSCI shall create a stream buffer of the given byte capacity and trigger level
//! with xStreamBufferCreate and xStreamBufferCreateStatic.

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};
use oxide_rtos::{
    pdPASS, pvPortMalloc, set_preemption, test_lock, vPortFree, vTaskEndScheduler, vTaskStartScheduler,
    xPortGetFreeHeapSize, xStreamBufferCreate, xStreamBufferCreateStatic, xStreamBufferReceive, xStreamBufferSend,
    xTaskCreate, StaticStreamBuffer_t, StreamBufferHandle_t, MALLOC_FAIL_HITS,
};
use std::sync::Mutex;

const CAPACITY: usize = 16;

static DYN: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static STAT: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static ROUND_TRIP: Mutex<Vec<(usize, usize, u8)>> = Mutex::new(Vec::new());
static FILL_DYN: AtomicUsize = AtomicUsize::new(usize::MAX);
static FILL_STAT: AtomicUsize = AtomicUsize::new(usize::MAX);

fn one_byte(handle: StreamBufferHandle_t, value: u8) -> (usize, usize, u8) {
    let sent = xStreamBufferSend(handle, &value as *const u8 as *const c_void, 1, 0);
    let mut out = 0u8;
    let got = xStreamBufferReceive(handle, &mut out as *mut u8 as *mut c_void, 1, 0);
    (sent, got, out)
}

extern "C" fn exercise(_arg: *mut c_void) {
    let dynamic = DYN.load(Ordering::SeqCst) as StreamBufferHandle_t;
    let fixed = STAT.load(Ordering::SeqCst) as StreamBufferHandle_t;
    {
        let mut log = ROUND_TRIP.lock().unwrap_or_else(|e| e.into_inner());
        log.push(one_byte(dynamic, 0x5A));
        log.push(one_byte(fixed, 0xC3));
    }
    // A send larger than the capacity with zero wait stores only the capacity.
    let big = [0xEEu8; CAPACITY + 4];
    FILL_DYN.store(
        xStreamBufferSend(dynamic, big.as_ptr().cast(), big.len(), 0),
        Ordering::SeqCst,
    );
    FILL_STAT.store(
        xStreamBufferSend(fixed, big.as_ptr().cast(), big.len(), 0),
        Ordering::SeqCst,
    );
    vTaskEndScheduler();
}

#[test]
fn dynamic_and_static_buffers_are_created_with_the_given_capacity() {
    let _guard = test_lock();
    set_preemption(true);
    ROUND_TRIP.lock().unwrap_or_else(|e| e.into_inner()).clear();
    let hooks_before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    // The reference static form needs one byte more storage than the capacity.
    let mut storage = vec![0u8; CAPACITY + 1];
    let mut object = Box::new(StaticStreamBuffer_t { bytes: [0; 256] });

    let dynamic = xStreamBufferCreate(CAPACITY, 1);
    let heap_before_static = xPortGetFreeHeapSize();
    let fixed = xStreamBufferCreateStatic(CAPACITY, 1, storage.as_mut_ptr(), &mut *object);
    let heap_after_static = xPortGetFreeHeapSize();
    assert!(!dynamic.is_null(), "dynamic handle");
    assert!(!fixed.is_null(), "static handle");
    assert_eq!(
        heap_before_static, heap_after_static,
        "static creation does not use the heap"
    );
    DYN.store(dynamic, Ordering::SeqCst);
    STAT.store(fixed, Ordering::SeqCst);

    let code = xTaskCreate(
        Some(exercise),
        c"buf".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();

    assert_eq!(
        *ROUND_TRIP.lock().unwrap_or_else(|e| e.into_inner()),
        vec![(1, 1, 0x5A), (1, 1, 0xC3)],
        "one byte round trip on each"
    );
    assert_eq!(FILL_DYN.load(Ordering::SeqCst), CAPACITY, "dynamic capacity");
    assert_eq!(FILL_STAT.load(Ordering::SeqCst), CAPACITY, "static capacity");
    assert_eq!(
        MALLOC_FAIL_HITS.load(Ordering::SeqCst),
        hooks_before,
        "no malloc-failed hook"
    );
    drop(storage);
}

#[test]
fn failed_dynamic_creation_returns_null_handle() {
    let _guard = test_lock();
    let mut held = Vec::new();
    let mut chunk = 4096usize;
    while chunk > 0 {
        let block = pvPortMalloc(chunk);
        if block.is_null() {
            chunk /= 2;
        } else {
            held.push(block);
        }
    }
    let handle = xStreamBufferCreate(CAPACITY, 1);
    assert!(handle.is_null(), "failed dynamic creation returns a null handle");
    for block in held {
        vPortFree(block);
    }
}
