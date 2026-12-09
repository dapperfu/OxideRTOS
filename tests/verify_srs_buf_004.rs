//! Host verification for SRS-BUF-004, written from the requirement text and STD-BUF-004.
//!
//! @relation(SRS-BUF-004)
//!
//! SRS-BUF-004: The OxideRTOS CSCI shall transfer discrete messages, each with its length, through
//! xMessageBufferCreate and the message-buffer send and receive services, rather than as an unstructured byte
//! stream.

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, Ordering};
use oxide_rtos::{
    pdPASS, set_preemption, test_lock, vTaskEndScheduler, vTaskStartScheduler, xMessageBufferCreate,
    xMessageBufferReceive, xMessageBufferSend, xTaskCreate, xTaskGetTickCount, MessageBufferHandle_t,
};
use std::sync::Mutex;

static BUF: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
type LogEntry = (&'static str, usize, Vec<u8>, u32);
static LOG: Mutex<Vec<LogEntry>> = Mutex::new(Vec::new());

fn buf() -> MessageBufferHandle_t {
    BUF.load(Ordering::SeqCst) as MessageBufferHandle_t
}

fn send(tag: &'static str, bytes: &[u8], wait: u32) {
    let start = xTaskGetTickCount();
    let n = xMessageBufferSend(buf(), bytes.as_ptr().cast(), bytes.len(), wait);
    LOG.lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((tag, n, Vec::new(), xTaskGetTickCount() - start));
}

fn recv(tag: &'static str, len: usize, wait: u32) {
    let mut out = vec![0u8; len];
    let start = xTaskGetTickCount();
    let n = xMessageBufferReceive(buf(), out.as_mut_ptr().cast(), len, wait);
    out.truncate(n.min(len));
    LOG.lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((tag, n, out, xTaskGetTickCount() - start));
}

extern "C" fn exercise(_arg: *mut c_void) {
    send("send-2", &[0xA1, 0xA2], 0);
    send("send-5", &[0xB1, 0xB2, 0xB3, 0xB4, 0xB5], 0);
    recv("recv-1", 16, 0);
    recv("recv-2", 16, 0);
    // A receive buffer shorter than the next message leaves that message in place.
    send("send-5b", &[0xC1, 0xC2, 0xC3, 0xC4, 0xC5], 0);
    recv("recv-short", 1, 0);
    recv("recv-after-short", 16, 0);
    // A message larger than the buffer is not stored, not even in part.
    send("send-oversize", &[0xDD; 40], 0);
    recv("recv-after-oversize", 64, 0);
    // An empty receive waits for the supplied ticks and returns no message.
    recv("recv-empty", 16, 3);
    vTaskEndScheduler();
}

#[test]
fn messages_keep_their_boundaries_and_lengths() {
    let _guard = test_lock();
    set_preemption(true);
    LOG.lock().unwrap_or_else(|e| e.into_inner()).clear();
    let handle = xMessageBufferCreate(32);
    assert!(!handle.is_null());
    BUF.store(handle, Ordering::SeqCst);
    let code = xTaskCreate(
        Some(exercise),
        c"msg".as_ptr(),
        4096,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();

    let log = LOG.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let get = |tag: &str| {
        log.iter()
            .find(|e| e.0 == tag)
            .cloned()
            .unwrap_or_else(|| panic!("missing {tag}: {log:?}"))
    };
    assert_eq!(get("send-2").1, 2);
    assert_eq!(get("send-5").1, 5);
    assert_eq!(
        (get("recv-1").1, get("recv-1").2),
        (2, vec![0xA1, 0xA2]),
        "first message alone"
    );
    assert_eq!(
        (get("recv-2").1, get("recv-2").2),
        (5, vec![0xB1, 0xB2, 0xB3, 0xB4, 0xB5]),
        "second message alone"
    );
    assert_eq!(get("send-5b").1, 5);
    assert_eq!(get("recv-short").1, 0, "too-short receive buffer returns no message");
    assert_eq!(
        get("recv-after-short").2,
        vec![0xC1, 0xC2, 0xC3, 0xC4, 0xC5],
        "message kept whole"
    );
    assert_eq!(get("send-oversize").1, 0, "oversized message not sent");
    assert_eq!(get("recv-after-oversize").1, 0, "no partial message stored");
    let empty = get("recv-empty");
    assert_eq!((empty.1, empty.3), (0, 3), "empty receive times out after 3 ticks");
}
