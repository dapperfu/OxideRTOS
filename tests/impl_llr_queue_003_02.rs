//! Host checks written from the text of LLR-QUEUE-003-02.
//!
//! @relation(LLR-QUEUE-003-02)

use core::ffi::c_void;
use oxide_rtos::{pdPASS, test_lock, xQueueCreate, xQueueReceive, xQueueSendToBack, xQueueSendToFront};

fn receive(queue: oxide_rtos::QueueHandle_t) -> u32 {
    let mut out = 0u32;
    assert_eq!(xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, 0), pdPASS);
    out
}

#[test]
fn item_sent_to_front_is_received_next() {
    let _guard = test_lock();
    let queue = xQueueCreate(4, 4);
    let a = 0xAu32;
    let b = 0xBu32;
    assert_eq!(xQueueSendToBack(queue, &a as *const u32 as *const c_void, 0), pdPASS);
    assert_eq!(xQueueSendToFront(queue, &b as *const u32 as *const c_void, 0), pdPASS);
    assert_eq!(receive(queue), b);
    assert_eq!(receive(queue), a);
}

#[test]
fn front_send_on_an_empty_queue_is_received_next() {
    let _guard = test_lock();
    let queue = xQueueCreate(2, 4);
    let b = 0xBu32;
    assert_eq!(xQueueSendToFront(queue, &b as *const u32 as *const c_void, 0), pdPASS);
    assert_eq!(receive(queue), b);
}
