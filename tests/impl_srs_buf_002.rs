//! Host checks written from the text of SRS-BUF-002.
//!
//! @relation(SRS-BUF-002)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use oxide_rtos::{
    pdPASS, test_lock, vTaskEndScheduler, vTaskStartScheduler, xStreamBufferCreate, xStreamBufferReceive,
    xStreamBufferSend, xTaskCreate, xTaskGetTickCount, StreamBufferHandle_t,
};

static STREAM: AtomicUsize = AtomicUsize::new(0);
static SENT: AtomicUsize = AtomicUsize::new(usize::MAX);
static TICKS: AtomicU32 = AtomicU32::new(u32::MAX);
static ORDER: AtomicU32 = AtomicU32::new(0);

fn stream() -> StreamBufferHandle_t {
    STREAM.load(Ordering::SeqCst) as StreamBufferHandle_t
}

extern "C" fn sender(_arg: *mut c_void) {
    let first = [1u8, 2];
    assert_eq!(xStreamBufferSend(stream(), first.as_ptr().cast(), 2, 0), 2);
    // Four bytes cannot fit in the two free bytes, so the send blocks for its 3 ticks,
    // then writes the two bytes that fit.
    let more = [3u8, 4, 5, 6];
    let start = xTaskGetTickCount();
    SENT.store(
        xStreamBufferSend(stream(), more.as_ptr().cast(), 4, 3),
        Ordering::SeqCst,
    );
    TICKS.store(xTaskGetTickCount().wrapping_sub(start), Ordering::SeqCst);
    let mut out = [0u8; 4];
    let got = xStreamBufferReceive(stream(), out.as_mut_ptr().cast(), 4, 0);
    if got == 4 && out == [1, 2, 3, 4] {
        ORDER.store(1, Ordering::SeqCst);
    }
    vTaskEndScheduler();
}

#[test]
fn a_send_that_cannot_complete_blocks_for_its_wait_then_writes_what_fits() {
    let _guard = test_lock();
    let s = xStreamBufferCreate(4, 1);
    assert!(!s.is_null());
    STREAM.store(s as usize, Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(sender),
            c"s".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(SENT.load(Ordering::SeqCst), 2);
    assert_eq!(TICKS.load(Ordering::SeqCst), 3);
    assert_eq!(ORDER.load(Ordering::SeqCst), 1);
}
