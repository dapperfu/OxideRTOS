//! Host verification for SRS-QUEUE-002, written from the requirement text and STD-QUEUE-002.
//!
//! @relation(SRS-QUEUE-002)
//!
//! Requirement: The OxideRTOS CSCI shall store each queued item by copy, using the item size given
//! when the queue was created.
//!
//! Expected results: a value of 42 sent from a caller variable that is then set to 0 is received
//! as 42 (STD-QUEUE-002). Each stored item is a copy of exactly the creation item size: bytes past
//! that size are neither stored nor written to the receiver. A pointer item is stored as the
//! pointer value.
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

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
struct Record {
    a: u32,
    b: u16,
    c: [u8; 6],
}

extern "C" fn task_u32(_arg: *mut c_void) {
    let queue = xQueueCreate(2, core::mem::size_of::<u32>() as UBaseType_t);
    let mut value = 42u32;
    rec(0, xQueueSend(queue, &value as *const u32 as *const c_void, 0) as i64);
    value = 0;
    rec(1, value as i64);
    let (code, out) = receive(queue, 0);
    rec(2, code);
    rec(3, out);
    vTaskEndScheduler();
}

extern "C" fn task_struct(_arg: *mut c_void) {
    let size = core::mem::size_of::<Record>();
    let queue = xQueueCreate(2, size as UBaseType_t);
    let mut first = Record {
        a: 0x1122_3344,
        b: 0x5566,
        c: [1, 2, 3, 4, 5, 6],
    };
    let second = Record { a: 7, b: 8, c: [9; 6] };
    rec(0, xQueueSend(queue, &first as *const Record as *const c_void, 0) as i64);
    rec(
        1,
        xQueueSend(queue, &second as *const Record as *const c_void, 0) as i64,
    );
    // The caller reuses its buffer after the send.
    first = Record { a: 0, b: 0, c: [0; 6] };
    let _ = first;
    let mut out = [0xA5u8; 64];
    rec(2, xQueueReceive(queue, out.as_mut_ptr() as *mut c_void, 0) as i64);
    let got_first = unsafe { core::ptr::read_unaligned(out.as_ptr() as *const Record) };
    rec(
        3,
        (got_first
            == Record {
                a: 0x1122_3344,
                b: 0x5566,
                c: [1, 2, 3, 4, 5, 6],
            }) as i64,
    );
    rec(4, out[size..].iter().all(|byte| *byte == 0xA5) as i64);
    let mut out2 = [0xA5u8; 64];
    rec(5, xQueueReceive(queue, out2.as_mut_ptr() as *mut c_void, 0) as i64);
    let got_second = unsafe { core::ptr::read_unaligned(out2.as_ptr() as *const Record) };
    rec(6, (got_second == second) as i64);
    rec(7, out2[size..].iter().all(|byte| *byte == 0xA5) as i64);
    vTaskEndScheduler();
}

extern "C" fn task_three_bytes(_arg: *mut c_void) {
    // An item size that is not a word: only three bytes of the source are stored.
    let queue = xQueueCreate(1, 3);
    let source = [0x10u8, 0x20, 0x30, 0x40, 0x50];
    rec(0, xQueueSend(queue, source.as_ptr() as *const c_void, 0) as i64);
    let mut out = [0xFFu8; 5];
    rec(1, xQueueReceive(queue, out.as_mut_ptr() as *mut c_void, 0) as i64);
    rec(2, (out == [0x10, 0x20, 0x30, 0xFF, 0xFF]) as i64);
    vTaskEndScheduler();
}

static TARGET: u32 = 0x5A5A_5A5A;

extern "C" fn task_pointer(_arg: *mut c_void) {
    let size = core::mem::size_of::<*const u32>();
    let queue = xQueueCreate(1, size as UBaseType_t);
    let mut pointer: *const u32 = &TARGET;
    rec(
        0,
        xQueueSend(queue, &pointer as *const *const u32 as *const c_void, 0) as i64,
    );
    pointer = core::ptr::null();
    let _ = pointer;
    let mut out: *const u32 = core::ptr::null();
    rec(
        1,
        xQueueReceive(queue, &mut out as *mut *const u32 as *mut c_void, 0) as i64,
    );
    rec(2, core::ptr::eq(out, &TARGET) as i64);
    vTaskEndScheduler();
}

#[test]
fn value_is_copied_so_the_caller_variable_can_change() {
    let _guard = test_lock();
    run(task_u32);
    assert_eq!(got(0), pdPASS as i64);
    assert_eq!(got(1), 0);
    assert_eq!(got(2), pdPASS as i64);
    assert_eq!(got(3), 42, "STD-QUEUE-002: received value is not 42");
}

#[test]
fn multi_field_item_is_copied_using_the_creation_item_size() {
    let _guard = test_lock();
    run(task_struct);
    for slot in [0, 1, 2, 5] {
        assert_eq!(got(slot), pdPASS as i64, "slot {slot}");
    }
    assert_eq!(got(3), 1, "first item was not copied intact");
    assert_eq!(got(4), 1, "receive wrote past the item size");
    assert_eq!(got(6), 1, "second item was not copied intact");
    assert_eq!(got(7), 1, "receive wrote past the item size");
}

#[test]
fn odd_item_size_copies_only_that_many_bytes() {
    let _guard = test_lock();
    run(task_three_bytes);
    assert_eq!(got(0), pdPASS as i64);
    assert_eq!(got(1), pdPASS as i64);
    assert_eq!(got(2), 1, "a 3-byte item did not copy exactly 3 bytes");
}

#[test]
fn pointer_item_is_stored_as_the_pointer_value() {
    let _guard = test_lock();
    run(task_pointer);
    assert_eq!(got(0), pdPASS as i64);
    assert_eq!(got(1), pdPASS as i64);
    assert_eq!(got(2), 1, "the received pointer is not the pointer that was sent");
}
