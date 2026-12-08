//! Host checks written from the text of LLR-QUEUE-003-01.
//!
//! @relation(LLR-QUEUE-003-01)

use core::ffi::c_void;
use oxide_rtos::{pdPASS, test_lock, xQueueCreate, xQueueReceive, xQueueSend, xQueueSendToBack};

#[test]
fn send_and_send_to_back_append_in_order() {
    let _guard = test_lock();
    let queue = xQueueCreate(4, 4);
    assert!(!queue.is_null());
    let a = 0xAu32;
    let b = 0xBu32;
    assert_eq!(xQueueSend(queue, &a as *const u32 as *const c_void, 0), pdPASS);
    assert_eq!(xQueueSendToBack(queue, &b as *const u32 as *const c_void, 0), pdPASS);
    let mut out = 0u32;
    assert_eq!(xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, 0), pdPASS);
    assert_eq!(out, a);
    assert_eq!(xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, 0), pdPASS);
    assert_eq!(out, b);
}

#[test]
fn send_to_back_appends_after_existing_items() {
    let _guard = test_lock();
    let queue = xQueueCreate(4, 4);
    for item in [1u32, 2, 3] {
        assert_eq!(xQueueSendToBack(queue, &item as *const u32 as *const c_void, 0), pdPASS);
    }
    for expected in [1u32, 2, 3] {
        let mut out = 0u32;
        assert_eq!(xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, 0), pdPASS);
        assert_eq!(out, expected);
    }
}
