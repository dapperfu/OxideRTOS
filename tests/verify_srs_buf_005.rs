//! Host verification for SRS-BUF-005, written from the requirement text and STD-BUF-005.
//!
//! @relation(SRS-BUF-005)
//!
//! SRS-BUF-005: The OxideRTOS CSCI shall implement each stream buffer and each message buffer for one writer and
//! one reader, as the FreeRTOS Kernel V11.3.3 reference requires.

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicUsize, Ordering};
use oxide_rtos::{
    pdPASS, set_asserts, set_preemption, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler,
    xMessageBufferCreate, xMessageBufferReceive, xMessageBufferSend, xStreamBufferCreate, xStreamBufferReceive,
    xStreamBufferSend, xTaskCreate, ASSERT_HITS,
};

static BUF: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static MESSAGE: AtomicBool = AtomicBool::new(false);
static GOT: AtomicUsize = AtomicUsize::new(usize::MAX);
static GOT_BYTE: AtomicU32 = AtomicU32::new(0);
static HITS_AT_START: AtomicU32 = AtomicU32::new(0);
static HITS_SEEN: AtomicU32 = AtomicU32::new(0);

fn send(bytes: &[u8], wait: u32) -> usize {
    let b = BUF.load(Ordering::SeqCst);
    if MESSAGE.load(Ordering::SeqCst) {
        xMessageBufferSend(b, bytes.as_ptr().cast(), bytes.len(), wait)
    } else {
        xStreamBufferSend(b, bytes.as_ptr().cast(), bytes.len(), wait)
    }
}

fn recv(out: &mut [u8], wait: u32) -> usize {
    let b = BUF.load(Ordering::SeqCst);
    if MESSAGE.load(Ordering::SeqCst) {
        xMessageBufferReceive(b, out.as_mut_ptr().cast(), out.len(), wait)
    } else {
        xStreamBufferReceive(b, out.as_mut_ptr().cast(), out.len(), wait)
    }
}

extern "C" fn pair_reader(_arg: *mut c_void) {
    let mut out = [0u8; 4];
    let n = recv(&mut out, 20);
    GOT.store(n, Ordering::SeqCst);
    GOT_BYTE.store(out[0] as u32, Ordering::SeqCst);
    HITS_SEEN.store(ASSERT_HITS.load(Ordering::SeqCst), Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn pair_writer(_arg: *mut c_void) {
    let _ = send(&[0x42], 0);
    vTaskDelay(30);
    vTaskEndScheduler();
}

extern "C" fn writer_a(_arg: *mut c_void) {
    // Fill so that no 8-byte send fits, then block as the one writer. Capacity is 16: a stream needs
    // 16 bytes to be full; one 8-byte message plus its length prefix leaves too little room for another.
    let first: &[u8] = if MESSAGE.load(Ordering::SeqCst) {
        &[1; 8]
    } else {
        &[1; 16]
    };
    let _ = send(first, 0);
    let _ = send(&[9, 9, 9, 9, 9, 9, 9, 9], 10);
    vTaskDelay(100);
}

extern "C" fn writer_b(_arg: *mut c_void) {
    // Second writer on the same buffer while the first is waiting.
    let _ = send(&[7, 7, 7, 7, 7, 7, 7, 7], 5);
    HITS_SEEN.store(ASSERT_HITS.load(Ordering::SeqCst), Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn reader_a(_arg: *mut c_void) {
    let mut out = [0u8; 16];
    let _ = recv(&mut out, 10);
    vTaskDelay(100);
}

extern "C" fn reader_b(_arg: *mut c_void) {
    let mut out = [0u8; 16];
    let _ = recv(&mut out, 5);
    HITS_SEEN.store(ASSERT_HITS.load(Ordering::SeqCst), Ordering::SeqCst);
    vTaskEndScheduler();
}

fn setup(message: bool, capacity: usize) {
    set_preemption(true);
    set_asserts(true);
    MESSAGE.store(message, Ordering::SeqCst);
    let handle = if message {
        xMessageBufferCreate(capacity)
    } else {
        xStreamBufferCreate(capacity, 1)
    };
    assert!(!handle.is_null());
    BUF.store(handle, Ordering::SeqCst);
    GOT.store(usize::MAX, Ordering::SeqCst);
    HITS_AT_START.store(ASSERT_HITS.load(Ordering::SeqCst), Ordering::SeqCst);
    HITS_SEEN.store(u32::MAX, Ordering::SeqCst);
}

fn spawn(entry: extern "C" fn(*mut c_void), priority: u32) {
    let code = xTaskCreate(
        Some(entry),
        c"party".as_ptr(),
        2048,
        core::ptr::null_mut(),
        priority,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
}

fn single_pair(message: bool) {
    let _guard = test_lock();
    setup(message, 16);
    spawn(pair_reader, 2);
    spawn(pair_writer, 1);
    vTaskStartScheduler();
    assert_eq!(
        GOT.load(Ordering::SeqCst),
        1,
        "one writer and one reader complete a transfer"
    );
    assert_eq!(GOT_BYTE.load(Ordering::SeqCst), 0x42);
    assert_eq!(
        HITS_SEEN.load(Ordering::SeqCst),
        HITS_AT_START.load(Ordering::SeqCst),
        "no assertion"
    );
}

fn second_writer(message: bool) {
    let _guard = test_lock();
    setup(message, 16);
    spawn(writer_a, 3);
    spawn(writer_b, 2);
    vTaskStartScheduler();
    assert!(HITS_SEEN.load(Ordering::SeqCst) != u32::MAX, "second writer returned");
    assert!(
        HITS_SEEN.load(Ordering::SeqCst) > HITS_AT_START.load(Ordering::SeqCst),
        "second writer runs the assertion hook"
    );
}

fn second_reader(message: bool) {
    let _guard = test_lock();
    setup(message, 16);
    spawn(reader_a, 3);
    spawn(reader_b, 2);
    vTaskStartScheduler();
    assert!(HITS_SEEN.load(Ordering::SeqCst) != u32::MAX, "second reader returned");
    assert!(
        HITS_SEEN.load(Ordering::SeqCst) > HITS_AT_START.load(Ordering::SeqCst),
        "second reader runs the assertion hook"
    );
}

#[test]
fn stream_single_writer_and_reader_complete_a_transfer() {
    single_pair(false);
}

#[test]
fn message_single_writer_and_reader_complete_a_transfer() {
    single_pair(true);
}

#[test]
fn stream_second_writer_runs_assertion_hook() {
    second_writer(false);
}

#[test]
fn message_second_writer_runs_assertion_hook() {
    second_writer(true);
}

#[test]
fn stream_second_reader_runs_assertion_hook() {
    second_reader(false);
}

#[test]
fn message_second_reader_runs_assertion_hook() {
    second_reader(true);
}
