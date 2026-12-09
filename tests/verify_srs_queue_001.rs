//! Host verification for SRS-QUEUE-001, written from the requirement text and STD-QUEUE-001.
//!
//! @relation(SRS-QUEUE-001)
//!
//! Requirement: The OxideRTOS CSCI shall create a queue of fixed length and fixed item size with
//! xQueueCreate and xQueueCreateStatic, returning a null handle when creation fails, as the
//! FreeRTOS Kernel V11.3.3 reference describes.
//!
//! Expected results: static creation returns a handle; dynamic creation returns a handle when the
//! heap can hold the queue and a null handle when it cannot (STD-QUEUE-001). The created queue
//! holds exactly its length of items of its item size. Creation that the reference rejects
//! (length zero, no control block, storage given for a zero item size) returns a null handle.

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

/// Fill a queue with sends that do not wait. Return the count accepted before the first failure.
fn fill(queue: QueueHandle_t, limit: u32) -> i64 {
    let mut accepted = 0;
    for value in 0..limit {
        if xQueueSend(queue, &value as *const u32 as *const c_void, 0) != pdPASS {
            break;
        }
        accepted += 1;
    }
    accepted
}

extern "C" fn task_static(_arg: *mut c_void) {
    let mut storage = [0u8; 3 * 4];
    let mut object = StaticQueue_t { bytes: [0; 768] };
    let queue = xQueueCreateStatic(3, 4, storage.as_mut_ptr(), &mut object);
    rec(0, queue.is_null() as i64);
    if !queue.is_null() {
        // Fixed length: three items fit and a fourth does not.
        rec(1, fill(queue, 10));
        // Fixed item size: a receive writes four bytes and no more.
        let mut out = [0xEEu8; 8];
        rec(2, xQueueReceive(queue, out.as_mut_ptr() as *mut c_void, 0) as i64);
        rec(3, u32::from_ne_bytes([out[0], out[1], out[2], out[3]]) as i64);
        rec(4, out[4..].iter().all(|byte| *byte == 0xEE) as i64);
    }
    vTaskEndScheduler();
}

extern "C" fn task_dynamic(_arg: *mut c_void) {
    let queue = xQueueCreate(5, 2);
    rec(0, queue.is_null() as i64);
    if !queue.is_null() {
        rec(1, fill(queue, 10));
        let mut out = [0xEEu8; 4];
        rec(2, xQueueReceive(queue, out.as_mut_ptr() as *mut c_void, 0) as i64);
        rec(3, (out[2] == 0xEE && out[3] == 0xEE) as i64);
    }
    vTaskEndScheduler();
}

extern "C" fn task_heap_exhausted(_arg: *mut c_void) {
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
    let queue = xQueueCreate(4, 4);
    rec(0, queue.is_null() as i64);
    for block in held {
        vPortFree(block);
    }
    vTaskEndScheduler();
}

extern "C" fn task_invalid(_arg: *mut c_void) {
    let mut storage = [0u8; 16];
    let mut object = StaticQueue_t { bytes: [0; 768] };
    rec(0, xQueueCreate(0, 4).is_null() as i64);
    rec(
        1,
        xQueueCreateStatic(0, 4, storage.as_mut_ptr(), &mut object).is_null() as i64,
    );
    rec(
        2,
        xQueueCreateStatic(2, 4, storage.as_mut_ptr(), null_mut()).is_null() as i64,
    );
    rec(3, xQueueCreateStatic(2, 4, null_mut(), &mut object).is_null() as i64);
    rec(
        4,
        xQueueCreateStatic(2, 0, storage.as_mut_ptr(), &mut object).is_null() as i64,
    );
    rec(5, xQueueCreate(UBaseType_t::MAX, UBaseType_t::MAX).is_null() as i64);
    vTaskEndScheduler();
}

#[test]
fn static_creation_returns_a_queue_of_fixed_length_and_item_size() {
    let _guard = test_lock();
    clear();
    start(task_static, 1);
    vTaskStartScheduler();
    assert_eq!(got(0), 0, "xQueueCreateStatic returned a null handle");
    assert_eq!(got(1), 3, "a length-3 queue accepted a different number of items");
    assert_eq!(got(2), pdPASS as i64);
    assert_eq!(got(3), 0, "first item received was not the first item sent");
    assert_eq!(got(4), 1, "receive wrote past the 4-byte item size");
}

#[test]
fn dynamic_creation_with_heap_available_returns_a_queue() {
    let _guard = test_lock();
    clear();
    start(task_dynamic, 1);
    vTaskStartScheduler();
    assert_eq!(got(0), 0, "xQueueCreate returned a null handle with heap available");
    assert_eq!(got(1), 5, "a length-5 queue accepted a different number of items");
    assert_eq!(got(2), pdPASS as i64);
    assert_eq!(got(3), 1, "receive wrote past the 2-byte item size");
}

#[test]
fn dynamic_creation_before_scheduler_start_returns_a_queue() {
    let _guard = test_lock();
    let queue = xQueueCreate(2, 4);
    assert!(!queue.is_null());
    assert_eq!(fill(queue, 10), 2);
}

#[test]
fn dynamic_creation_with_heap_exhausted_returns_null() {
    let _guard = test_lock();
    clear();
    start(task_heap_exhausted, 1);
    vTaskStartScheduler();
    assert_eq!(got(0), 1, "xQueueCreate returned a handle with the heap exhausted");
}

#[test]
fn creation_the_reference_rejects_returns_null() {
    let _guard = test_lock();
    clear();
    start(task_invalid, 1);
    vTaskStartScheduler();
    assert_eq!(got(0), 1, "xQueueCreate with length 0 returned a handle");
    assert_eq!(got(1), 1, "xQueueCreateStatic with length 0 returned a handle");
    assert_eq!(got(2), 1, "xQueueCreateStatic with no control block returned a handle");
    assert_eq!(
        got(3),
        1,
        "xQueueCreateStatic with item size 4 and no storage returned a handle"
    );
    assert_eq!(
        got(4),
        1,
        "xQueueCreateStatic with storage and item size 0 returned a handle"
    );
    assert_eq!(
        got(5),
        1,
        "xQueueCreate with a size that cannot be held returned a handle"
    );
}
