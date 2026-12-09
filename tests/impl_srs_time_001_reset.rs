//! Host checks written from the text of SRS-TIME-001: a queue reset that readies a
//! higher-priority sender.
//!
//! @relation(SRS-TIME-001)

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use oxide_rtos::{
    pdPASS, portMAX_DELAY, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler, xQueueCreate, xQueueReset,
    xQueueSend, xTaskCreate, QueueHandle_t,
};

static QUEUE: AtomicUsize = AtomicUsize::new(0);
static SENT: AtomicBool = AtomicBool::new(false);
static SENT_BEFORE_RETURN: AtomicBool = AtomicBool::new(false);

fn queue() -> QueueHandle_t {
    QUEUE.load(Ordering::SeqCst) as QueueHandle_t
}

extern "C" fn sender(_arg: *mut c_void) {
    let item = 1u32;
    xQueueSend(queue(), (&item as *const u32).cast(), 0);
    // The queue is full, so this send blocks until the reset makes room.
    xQueueSend(queue(), (&item as *const u32).cast(), portMAX_DELAY);
    SENT.store(true, Ordering::SeqCst);
    vTaskDelay(portMAX_DELAY);
}

extern "C" fn resetter(_arg: *mut c_void) {
    xQueueReset(queue());
    SENT_BEFORE_RETURN.store(SENT.load(Ordering::SeqCst), Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn a_sender_readied_by_a_reset_runs_before_the_reset_returns() {
    let _guard = test_lock();
    oxide_rtos::set_preemption(true);
    let q = xQueueCreate(1, 4);
    assert!(!q.is_null());
    QUEUE.store(q as usize, Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(sender),
            c"s".as_ptr(),
            2048,
            core::ptr::null_mut(),
            2,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    assert_eq!(
        xTaskCreate(
            Some(resetter),
            c"r".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert!(SENT_BEFORE_RETURN.load(Ordering::SeqCst));
}
