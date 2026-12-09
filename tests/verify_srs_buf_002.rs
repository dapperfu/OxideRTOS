//! Host verification for SRS-BUF-002, written from the requirement text and STD-BUF-002.
//!
//! @relation(SRS-BUF-002)
//!
//! SRS-BUF-002: The OxideRTOS CSCI shall copy bytes into a stream buffer with xStreamBufferSend and copy those
//! bytes out in the same order with xStreamBufferReceive, blocking a task send or receive up to the supplied tick
//! count when the buffer cannot complete the transfer.

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, Ordering};
use oxide_rtos::{
    pdPASS, set_preemption, test_lock, vTaskEndScheduler, vTaskStartScheduler, xStreamBufferCreate,
    xStreamBufferReceive, xStreamBufferSend, xTaskCreate, xTaskGetTickCount, StreamBufferHandle_t,
};
use std::sync::Mutex;

static BUF: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
type LogEntry = (&'static str, usize, Vec<u8>, u32);
static LOG: Mutex<Vec<LogEntry>> = Mutex::new(Vec::new());

fn log(tag: &'static str, count: usize, bytes: &[u8], elapsed: u32) {
    LOG.lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((tag, count, bytes.to_vec(), elapsed));
}

fn buf() -> StreamBufferHandle_t {
    BUF.load(Ordering::SeqCst) as StreamBufferHandle_t
}

fn send(bytes: &[u8], wait: u32) -> (usize, u32) {
    let start = xTaskGetTickCount();
    let n = xStreamBufferSend(buf(), bytes.as_ptr().cast(), bytes.len(), wait);
    (n, xTaskGetTickCount().wrapping_sub(start))
}

fn recv(len: usize, wait: u32) -> (usize, Vec<u8>, u32) {
    let mut out = vec![0u8; len];
    let start = xTaskGetTickCount();
    let n = xStreamBufferReceive(buf(), out.as_mut_ptr().cast(), len, wait);
    out.truncate(n.min(len));
    (n, out, xTaskGetTickCount().wrapping_sub(start))
}

extern "C" fn order_and_timeouts(_arg: *mut c_void) {
    // Bytes 1, 2, 3 come out in order.
    for b in [1u8, 2, 3] {
        let (n, t) = send(&[b], 0);
        log("send", n, &[b], t);
    }
    for _ in 0..3 {
        let (n, bytes, t) = recv(1, 0);
        log("recv", n, &bytes, t);
    }
    // Empty receive with a 4-tick timeout.
    let (n, bytes, t) = recv(1, 4);
    log("empty", n, &bytes, t);
    // Wrap the internal storage: capacity 4.
    let (n, t) = send(&[10, 11, 12], 0);
    log("wrap-send-a", n, &[], t);
    let (n, bytes, t) = recv(2, 0);
    log("wrap-recv-a", n, &bytes, t);
    let (n, t) = send(&[13, 14, 15], 0);
    log("wrap-send-b", n, &[], t);
    let (n, bytes, t) = recv(8, 0);
    log("wrap-recv-b", n, &bytes, t);
    // Partial send: 2 bytes stored in capacity 4, then a 4-byte send with no reader and a 3-tick timeout.
    let (n, t) = send(&[20, 21], 0);
    log("prefill", n, &[], t);
    let (n, t) = send(&[22, 23, 24, 25], 3);
    log("partial", n, &[], t);
    let (n, bytes, t) = recv(8, 0);
    log("partial-recv", n, &bytes, t);
    vTaskEndScheduler();
}

#[test]
fn bytes_keep_order_and_task_waits_time_out_after_supplied_ticks() {
    let _guard = test_lock();
    set_preemption(true);
    LOG.lock().unwrap_or_else(|e| e.into_inner()).clear();
    let handle = xStreamBufferCreate(4, 1);
    assert!(!handle.is_null());
    BUF.store(handle, Ordering::SeqCst);
    let code = xTaskCreate(
        Some(order_and_timeouts),
        c"buf".as_ptr(),
        4096,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();

    let log = LOG.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let get = |tag: &str| log.iter().filter(|e| e.0 == tag).cloned().collect::<Vec<_>>();
    let sends = get("send");
    assert!(
        sends.iter().all(|e| e.1 == 1 && e.3 == 0),
        "each byte stored without waiting: {sends:?}"
    );
    let recvs: Vec<u8> = get("recv").iter().flat_map(|e| e.2.clone()).collect();
    assert_eq!(recvs, vec![1, 2, 3], "same order out");

    let empty = &get("empty")[0];
    assert_eq!(empty.1, 0, "empty receive returns no bytes");
    assert_eq!(empty.3, 4, "empty receive blocks for 4 ticks");

    assert_eq!(get("wrap-send-a")[0].1, 3);
    assert_eq!(get("wrap-recv-a")[0].2, vec![10, 11]);
    assert_eq!(get("wrap-send-b")[0].1, 3);
    let wrap = &get("wrap-recv-b")[0];
    assert_eq!(wrap.1, 4, "receive returns the bytes available");
    assert_eq!(wrap.2, vec![12, 13, 14, 15], "order kept across the storage wrap");

    let partial = &get("partial")[0];
    assert_eq!(get("prefill")[0].1, 2);
    assert_eq!(partial.1, 2, "partial transfer when the timeout expires");
    assert_eq!(partial.3, 3, "send blocks up to 3 ticks");
    assert_eq!(get("partial-recv")[0].2, vec![20, 21, 22, 23]);
}
