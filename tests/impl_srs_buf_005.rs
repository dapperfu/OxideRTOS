//! Host checks written from the text of SRS-BUF-005.
//!
//! @relation(SRS-BUF-005)

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use oxide_rtos::{
    pdPASS, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler, xMessageBufferCreate, xMessageBufferReceive,
    xMessageBufferSend, xStreamBufferCreate, xStreamBufferReceive, xStreamBufferSend, xTaskCreate,
    StreamBufferHandle_t, ASSERT_HITS,
};

static BUF: AtomicUsize = AtomicUsize::new(0);
static MESSAGE: AtomicBool = AtomicBool::new(false);
static DELTA: AtomicU32 = AtomicU32::new(u32::MAX);
static START: AtomicU32 = AtomicU32::new(0);

fn buf() -> StreamBufferHandle_t {
    BUF.load(Ordering::SeqCst) as StreamBufferHandle_t
}

fn send(bytes: &[u8], wait: u32) -> usize {
    if MESSAGE.load(Ordering::SeqCst) {
        xMessageBufferSend(buf(), bytes.as_ptr().cast(), bytes.len(), wait)
    } else {
        xStreamBufferSend(buf(), bytes.as_ptr().cast(), bytes.len(), wait)
    }
}

fn recv(out: &mut [u8], wait: u32) -> usize {
    if MESSAGE.load(Ordering::SeqCst) {
        xMessageBufferReceive(buf(), out.as_mut_ptr().cast(), out.len(), wait)
    } else {
        xStreamBufferReceive(buf(), out.as_mut_ptr().cast(), out.len(), wait)
    }
}

extern "C" fn first_writer(_arg: *mut c_void) {
    // Fill the 16-byte buffer (a message also stores its length), then wait as the one writer.
    let fill = if MESSAGE.load(Ordering::SeqCst) { 8 } else { 16 };
    let _ = send(&[1; 16][..fill], 0);
    let _ = send(&[2; 8], 10);
    vTaskDelay(100);
}

extern "C" fn second_writer(_arg: *mut c_void) {
    START.store(ASSERT_HITS.load(Ordering::SeqCst), Ordering::SeqCst);
    let _ = send(&[3; 8], 5);
    DELTA.store(
        ASSERT_HITS.load(Ordering::SeqCst) - START.load(Ordering::SeqCst),
        Ordering::SeqCst,
    );
    vTaskEndScheduler();
}

extern "C" fn first_reader(_arg: *mut c_void) {
    let mut out = [0u8; 16];
    let _ = recv(&mut out, 10);
    vTaskDelay(100);
}

extern "C" fn second_reader(_arg: *mut c_void) {
    START.store(ASSERT_HITS.load(Ordering::SeqCst), Ordering::SeqCst);
    let mut out = [0u8; 16];
    let _ = recv(&mut out, 5);
    DELTA.store(
        ASSERT_HITS.load(Ordering::SeqCst) - START.load(Ordering::SeqCst),
        Ordering::SeqCst,
    );
    vTaskEndScheduler();
}

extern "C" fn one_writer(_arg: *mut c_void) {
    let _ = send(&[0x42], 0);
    vTaskDelay(30);
}

extern "C" fn one_reader(_arg: *mut c_void) {
    START.store(ASSERT_HITS.load(Ordering::SeqCst), Ordering::SeqCst);
    let mut out = [0u8; 4];
    let got = recv(&mut out, 20);
    let ok = got == 1 && out[0] == 0x42;
    let delta = ASSERT_HITS.load(Ordering::SeqCst) - START.load(Ordering::SeqCst);
    DELTA.store(if ok { delta } else { u32::MAX }, Ordering::SeqCst);
    vTaskEndScheduler();
}

fn run(message: bool, first: extern "C" fn(*mut c_void), second: extern "C" fn(*mut c_void)) -> u32 {
    let _guard = test_lock();
    oxide_rtos::set_asserts(true);
    MESSAGE.store(message, Ordering::SeqCst);
    DELTA.store(u32::MAX, Ordering::SeqCst);
    let b = if message {
        xMessageBufferCreate(16)
    } else {
        xStreamBufferCreate(16, 1)
    };
    assert!(!b.is_null());
    BUF.store(b as usize, Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(first),
            c"a".as_ptr(),
            2048,
            core::ptr::null_mut(),
            3,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    assert_eq!(
        xTaskCreate(
            Some(second),
            c"b".as_ptr(),
            2048,
            core::ptr::null_mut(),
            2,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    DELTA.load(Ordering::SeqCst)
}

#[test]
fn one_writer_and_one_reader_complete_a_transfer_without_an_assertion() {
    assert_eq!(run(false, one_writer, one_reader), 0);
    assert_eq!(run(true, one_writer, one_reader), 0);
}

#[test]
fn a_second_waiting_writer_runs_the_assertion_hook() {
    assert!(run(false, first_writer, second_writer) >= 1);
    assert!(run(true, first_writer, second_writer) >= 1);
}

#[test]
fn a_second_waiting_reader_runs_the_assertion_hook() {
    assert!(run(false, first_reader, second_reader) >= 1);
    assert!(run(true, first_reader, second_reader) >= 1);
}
