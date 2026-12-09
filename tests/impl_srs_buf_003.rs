//! Host checks written from the text of SRS-BUF-003.
//!
//! @relation(SRS-BUF-003)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use oxide_rtos::{
    pdPASS, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler, xStreamBufferCreate, xStreamBufferReceive,
    xStreamBufferSend, xTaskCreate, xTaskGetTickCount, StreamBufferHandle_t,
};

static STREAM: AtomicUsize = AtomicUsize::new(0);
static GOT: AtomicUsize = AtomicUsize::new(usize::MAX);
static TICKS: AtomicU32 = AtomicU32::new(u32::MAX);
static BYTES: AtomicU32 = AtomicU32::new(0);

fn stream() -> StreamBufferHandle_t {
    STREAM.load(Ordering::SeqCst) as StreamBufferHandle_t
}

extern "C" fn reader(_arg: *mut c_void) {
    let mut out = [0u8; 8];
    let start = xTaskGetTickCount();
    GOT.store(
        xStreamBufferReceive(stream(), out.as_mut_ptr().cast(), 8, 5),
        Ordering::SeqCst,
    );
    TICKS.store(xTaskGetTickCount().wrapping_sub(start), Ordering::SeqCst);
    BYTES.store(u32::from(out[0]) << 8 | u32::from(out[1]), Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn writer(_arg: *mut c_void) {
    // Two bytes stay below the trigger level of 4, so the reader is not woken early.
    let data = [7u8, 9];
    xStreamBufferSend(stream(), data.as_ptr().cast(), 2, 0);
    vTaskDelay(100);
}

#[test]
fn a_reader_below_the_trigger_waits_its_ticks_then_reads_the_stored_bytes() {
    let _guard = test_lock();
    let s = xStreamBufferCreate(16, 4);
    assert!(!s.is_null());
    STREAM.store(s as usize, Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(reader),
            c"r".as_ptr(),
            2048,
            core::ptr::null_mut(),
            2,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    assert_eq!(
        xTaskCreate(
            Some(writer),
            c"w".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(TICKS.load(Ordering::SeqCst), 5);
    assert_eq!(GOT.load(Ordering::SeqCst), 2);
    assert_eq!(BYTES.load(Ordering::SeqCst), 7 << 8 | 9);
}
