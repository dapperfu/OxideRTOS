//! Host verification for LLR-SEM-001-04, written from the requirement text and STD-SEM-001-04.
//!
//! @relation(LLR-SEM-001-04)
//!
//! Requirement: The OxideRTOS CSCI shall create a counting semaphore with
//! xSemaphoreCreateCountingStatic from caller-provided storage.
//!
//! Expected results: xSemaphoreCreateCountingStatic returns a non-null handle (STD-SEM-001-04) and
//! does not run the malloc-failed hook. The handle is the caller-provided storage, and the free
//! heap size does not change. A null storage pointer is rejected with a null handle as the
//! reference describes. With a maximum of 3 and an initial count of 1 (STD inputs), one take
//! succeeds and a second take without a give does not; three gives are accepted and a fourth is
//! not. A maximum of 0, or an initial count above the maximum, is rejected with a null handle as
//! the reference describes.
#![allow(dead_code)]

use core::ffi::c_void;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicI64, Ordering::SeqCst};
use oxide_rtos::*;

static R: [AtomicI64; 32] = [const { AtomicI64::new(0) }; 32];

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

extern "C" fn task_create(_arg: *mut c_void) {
    let mut object = StaticQueue_t { bytes: [0; 768] };
    let hooks = MALLOC_FAIL_HITS.load(SeqCst) as i64;
    let heap = xPortGetFreeHeapSize() as i64;
    let sem = xSemaphoreCreateCountingStatic(3, 1, &mut object);
    rec(0, sem.is_null() as i64);
    rec(1, MALLOC_FAIL_HITS.load(SeqCst) as i64 - hooks);
    rec(2, xPortGetFreeHeapSize() as i64 - heap);
    rec(
        3,
        (sem == &mut object as *mut StaticQueue_t as SemaphoreHandle_t) as i64,
    );
    if !sem.is_null() {
        rec(4, xSemaphoreTake(sem, 0) as i64);
        rec(5, xSemaphoreTake(sem, 0) as i64);
        rec(6, xSemaphoreGive(sem) as i64);
        rec(7, xSemaphoreGive(sem) as i64);
        rec(8, xSemaphoreGive(sem) as i64);
        rec(9, xSemaphoreGive(sem) as i64);
    }
    let mut spare = StaticQueue_t { bytes: [0; 768] };
    rec(20, xSemaphoreCreateCountingStatic(0, 0, &mut spare).is_null() as i64);
    rec(21, xSemaphoreCreateCountingStatic(2, 3, &mut spare).is_null() as i64);
    rec(22, xSemaphoreCreateCountingStatic(3, 1, null_mut()).is_null() as i64);
    vTaskEndScheduler();
}

#[test]
fn creation_returns_a_working_handle() {
    let _guard = test_lock();
    run(task_create);
    assert_eq!(got(0), 0, "xSemaphoreCreateCountingStatic returned a null handle");
    assert_eq!(got(1), 0, "static creation ran the malloc-failed hook");
    assert_eq!(got(2), 0, "static creation used the heap");
    assert_eq!(got(3), 1, "the handle is not the caller-provided storage");
    assert_eq!(got(4), pdPASS as i64, "counting behaviour step 0");
    assert_eq!(got(5), pdFAIL as i64, "counting behaviour step 1");
    assert_eq!(got(6), pdPASS as i64, "counting behaviour step 2");
    assert_eq!(got(7), pdPASS as i64, "counting behaviour step 3");
    assert_eq!(got(8), pdPASS as i64, "counting behaviour step 4");
    assert_eq!(got(9), pdFAIL as i64, "counting behaviour step 5");
    assert_eq!(got(20), 1, "a maximum of 0 returned a handle");
    assert_eq!(got(21), 1, "an initial count above the maximum returned a handle");
    assert_eq!(got(22), 1, "null storage returned a handle");
}
