//! Host development checks for the queue requirements.
//!
//! These checks are written from the Software Test Description cases STD-QUEUE-*. They run on the
//! hosted build only. They do not replace the bench procedure and are not qualification evidence.

use core::ffi::c_void;
use oxide_rtos::{pvPortMalloc, test_lock, xQueueCreate, xQueueCreateStatic, QueueHandle_t, StaticQueue_t};

const fn blank_queue() -> StaticQueue_t {
    StaticQueue_t { bytes: [0; 768] }
}

/// STD-QUEUE-001: Queue creation
/// @relation(SRS-QUEUE-001)
#[test]
fn std_queue_001_queue_creation() {
    let _guard = test_lock();
    let mut object = blank_queue();
    let mut storage = [0u8; 4 * 4];

    // Step 1: static creation with a fixed length and item size, using caller storage.
    let fixed: QueueHandle_t = xQueueCreateStatic(4, 4, storage.as_mut_ptr(), &mut object);
    assert!(!fixed.is_null());

    // Abnormal inputs: creation fails, so the handle is null.
    let mut other = blank_queue();
    assert!(xQueueCreateStatic(0, 4, storage.as_mut_ptr(), &mut other).is_null());
    assert!(xQueueCreateStatic(4, 4, core::ptr::null_mut(), &mut other).is_null());
    assert!(xQueueCreateStatic(4, 0, storage.as_mut_ptr(), &mut other).is_null());
    assert!(xQueueCreateStatic(4, 4, storage.as_mut_ptr(), core::ptr::null_mut()).is_null());
    assert!(xQueueCreate(0, 4).is_null());

    // Step 2: dynamic creation while the heap can hold the queue.
    let dynamic = xQueueCreate(4, 4);
    assert!(!dynamic.is_null());

    // Step 2: dynamic creation with the heap exhausted.
    let mut size = 4096usize;
    while size >= 16 {
        let block: *mut c_void = pvPortMalloc(size);
        if block.is_null() {
            size /= 2;
        }
    }
    assert!(xQueueCreate(4, 4).is_null());
}
