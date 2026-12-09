//! Host checks for stream and message buffers.
//!
//! @relation(SRS-BUF-001)
//! @relation(SRS-BUF-002)

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, test_lock, vTaskEndScheduler, vTaskStartScheduler, xMessageBufferCreate, xMessageBufferReceive,
    xMessageBufferSend, xStreamBufferCreate, xStreamBufferReceive, xStreamBufferSend, xTaskCreate,
    MessageBufferHandle_t, StreamBufferHandle_t,
};

fn name(text: &CStr) -> *const i8 {
    text.as_ptr()
}

static MARK: AtomicU32 = AtomicU32::new(0);
static STREAM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static MESSAGE: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

extern "C" fn stream_worker(_arg: *mut c_void) {
    let stream = STREAM.load(Ordering::SeqCst) as StreamBufferHandle_t;
    let data = [9u8, 8, 7, 6];
    assert_eq!(xStreamBufferSend(stream, data.as_ptr().cast(), 4, 0), 4);
    let mut out = [0u8; 4];
    assert_eq!(xStreamBufferReceive(stream, out.as_mut_ptr().cast(), 4, 0), 4);
    MARK.store(u32::from(out[0]), Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn message_worker(_arg: *mut c_void) {
    let message = MESSAGE.load(Ordering::SeqCst) as MessageBufferHandle_t;
    let data = [3u8, 2];
    assert_eq!(xMessageBufferSend(message, data.as_ptr().cast(), 2, 0), 2);
    let mut out = [0u8; 4];
    assert_eq!(xMessageBufferReceive(message, out.as_mut_ptr().cast(), 4, 0), 2);
    MARK.store(u32::from(out[0] + out[1]), Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn stream_buffer_send_and_receive() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    let stream = xStreamBufferCreate(16, 1);
    assert!(!stream.is_null());
    STREAM.store(stream, Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(Some(stream_worker), name(c"stream"), 2048, core::ptr::null_mut(), 1, core::ptr::null_mut()),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 9);
}

#[test]
fn message_buffer_preserves_message_length() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    let message = xMessageBufferCreate(32);
    assert!(!message.is_null());
    MESSAGE.store(message, Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(Some(message_worker), name(c"msg"), 2048, core::ptr::null_mut(), 1, core::ptr::null_mut()),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 5);
}
