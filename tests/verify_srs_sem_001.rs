//! Host verification for SRS-SEM-001, written from the requirement text and STD-SEM-001-01 through
//! STD-SEM-001-08.
//!
//! @relation(SRS-SEM-001)
//!
//! Requirement: The OxideRTOS CSCI shall provide binary semaphores, counting semaphores, mutexes,
//! and recursive mutexes under the names xSemaphoreCreateBinary, xSemaphoreCreateCounting,
//! xSemaphoreCreateMutex, and xSemaphoreCreateRecursiveMutex, including the static-allocation forms
//! of those names in the FreeRTOS Kernel V11.3.3 reference.
//!
//! Expected results: each of the eight creation names returns a non-null handle; the static forms
//! do not run the malloc-failed hook (STD-SEM-001-01 through STD-SEM-001-08). The requirement
//! rationale states that a failed creation returns a null handle, so each dynamic form returns a
//! null handle when the heap is exhausted. The Inspection part of the qualification method is not
//! covered by this host test.
#![allow(dead_code)]

use core::ffi::c_void;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicI64, Ordering::SeqCst};
use oxide_rtos::*;

const ZERO: AtomicI64 = AtomicI64::new(0);
static R: [AtomicI64; 32] = [ZERO; 32];

fn rec(slot: usize, value: i64) {
    R[slot].store(value, SeqCst);
}

fn got(slot: usize) -> i64 {
    R[slot].load(SeqCst)
}

fn clear() {
    for slot in &R {
        slot.store(-99, SeqCst);
    }
}

fn start(entry: extern "C" fn(*mut c_void), priority: UBaseType_t) {
    let code = xTaskCreate(Some(entry), c"verify".as_ptr(), 4096, null_mut(), priority, null_mut());
    assert_eq!(code, pdPASS);
}

fn send(queue: QueueHandle_t, value: u32, wait: TickType_t) -> i64 {
    xQueueSend(queue, &value as *const u32 as *const c_void, wait) as i64
}

fn receive(queue: QueueHandle_t, wait: TickType_t) -> (i64, i64) {
    let mut out = 0xDEAD_BEEFu32;
    let code = xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, wait) as i64;
    (code, out as i64)
}

fn peek(queue: QueueHandle_t, wait: TickType_t) -> (i64, i64) {
    let mut out = 0xDEAD_BEEFu32;
    let code = xQueuePeek(queue, &mut out as *mut u32 as *mut c_void, wait) as i64;
    (code, out as i64)
}

fn run(entry: extern "C" fn(*mut c_void)) {
    clear();
    start(entry, 1);
    vTaskStartScheduler();
}

extern "C" fn task_all(_arg: *mut c_void) {
    let mut s1 = StaticQueue_t { bytes: [0; 768] };
    let mut s2 = StaticQueue_t { bytes: [0; 768] };
    let mut s3 = StaticQueue_t { bytes: [0; 768] };
    let mut s4 = StaticQueue_t { bytes: [0; 768] };
    let hooks = MALLOC_FAIL_HITS.load(SeqCst) as i64;
    let statics = [
        xSemaphoreCreateBinaryStatic(&mut s1),
        xSemaphoreCreateCountingStatic(3, 1, &mut s2),
        xSemaphoreCreateMutexStatic(&mut s3),
        xSemaphoreCreateRecursiveMutexStatic(&mut s4),
    ];
    rec(0, MALLOC_FAIL_HITS.load(SeqCst) as i64 - hooks);
    let dynamics = [
        xSemaphoreCreateBinary(),
        xSemaphoreCreateCounting(3, 1),
        xSemaphoreCreateMutex(),
        xSemaphoreCreateRecursiveMutex(),
    ];
    for (index, handle) in statics.iter().chain(dynamics.iter()).enumerate() {
        rec(1 + index, handle.is_null() as i64);
    }
    // Exhaust the heap, then the dynamic forms fail with a null handle.
    let mut held: Vec<*mut c_void> = Vec::new();
    let mut size = 4096usize;
    while size >= 1 {
        let block = pvPortMalloc(size);
        if block.is_null() {
            size /= 2;
        } else {
            held.push(block);
        }
    }
    rec(10, xSemaphoreCreateBinary().is_null() as i64);
    rec(11, xSemaphoreCreateCounting(3, 1).is_null() as i64);
    rec(12, xSemaphoreCreateMutex().is_null() as i64);
    rec(13, xSemaphoreCreateRecursiveMutex().is_null() as i64);
    for block in held {
        vPortFree(block);
    }
    vTaskEndScheduler();
}

#[test]
fn every_creation_name_returns_a_handle() {
    let _guard = test_lock();
    run(task_all);
    assert_eq!(got(0), 0, "a static form ran the malloc-failed hook");
    let names = [
        "xSemaphoreCreateBinaryStatic",
        "xSemaphoreCreateCountingStatic",
        "xSemaphoreCreateMutexStatic",
        "xSemaphoreCreateRecursiveMutexStatic",
        "xSemaphoreCreateBinary",
        "xSemaphoreCreateCounting",
        "xSemaphoreCreateMutex",
        "xSemaphoreCreateRecursiveMutex",
    ];
    for (index, name) in names.iter().enumerate() {
        assert_eq!(got(1 + index), 0, "{name} returned a null handle");
    }
    for (index, name) in names[4..].iter().enumerate() {
        assert_eq!(got(10 + index), 1, "{name} returned a handle with the heap exhausted");
    }
}
