//! Host verification for SRS-BUF-003, written from the requirement text and STD-BUF-003.
//!
//! @relation(SRS-BUF-003)
//!
//! SRS-BUF-003: The OxideRTOS CSCI shall unblock a stream-buffer reader when the stored byte count reaches the
//! trigger level, as the FreeRTOS Kernel V11.3.3 reference describes.

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicUsize, Ordering};
use oxide_rtos::{
    pdFALSE, pdPASS, set_preemption, test_lock, vPortSimulateInterruptEnter, vPortSimulateInterruptExit, vTaskDelay,
    vTaskEndScheduler, vTaskStartScheduler, xStreamBufferCreate, xStreamBufferReceive, xStreamBufferSend,
    xStreamBufferSendFromISR, xTaskCreate, xTaskGetTickCount, BaseType_t, StreamBufferHandle_t,
};
use std::sync::Mutex;

static BUF: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static READER_DONE: AtomicBool = AtomicBool::new(false);
static READ_COUNT: AtomicUsize = AtomicUsize::new(usize::MAX);
static READ_BYTES: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static READ_TICK: AtomicU32 = AtomicU32::new(u32::MAX);
static DONE_AFTER: Mutex<Vec<bool>> = Mutex::new(Vec::new());
static USE_ISR: AtomicBool = AtomicBool::new(false);
static READ_WAIT: AtomicU32 = AtomicU32::new(50);
static BYTES_TO_SEND: AtomicUsize = AtomicUsize::new(4);

fn buf() -> StreamBufferHandle_t {
    BUF.load(Ordering::SeqCst) as StreamBufferHandle_t
}

fn reset_marks() {
    READER_DONE.store(false, Ordering::SeqCst);
    READ_COUNT.store(usize::MAX, Ordering::SeqCst);
    READ_BYTES.lock().unwrap_or_else(|e| e.into_inner()).clear();
    READ_TICK.store(u32::MAX, Ordering::SeqCst);
    DONE_AFTER.lock().unwrap_or_else(|e| e.into_inner()).clear();
    USE_ISR.store(false, Ordering::SeqCst);
    READ_WAIT.store(50, Ordering::SeqCst);
    BYTES_TO_SEND.store(4, Ordering::SeqCst);
}

extern "C" fn reader(_arg: *mut c_void) {
    let mut out = [0u8; 8];
    let n = xStreamBufferReceive(
        buf(),
        out.as_mut_ptr().cast(),
        out.len(),
        READ_WAIT.load(Ordering::SeqCst),
    );
    READ_TICK.store(xTaskGetTickCount(), Ordering::SeqCst);
    READ_COUNT.store(n, Ordering::SeqCst);
    READ_BYTES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .extend_from_slice(&out[..n.min(8)]);
    READER_DONE.store(true, Ordering::SeqCst);
    // The writer ends the run; the reader stays out of the way.
    vTaskDelay(100);
}

extern "C" fn writer(_arg: *mut c_void) {
    for i in 0..BYTES_TO_SEND.load(Ordering::SeqCst) {
        let b = (i + 1) as u8;
        if USE_ISR.load(Ordering::SeqCst) {
            let mut woken: BaseType_t = pdFALSE;
            vPortSimulateInterruptEnter();
            let _ = xStreamBufferSendFromISR(buf(), &b as *const u8 as *const c_void, 1, &mut woken);
            vPortSimulateInterruptExit();
        } else {
            let _ = xStreamBufferSend(buf(), &b as *const u8 as *const c_void, 1, 0);
        }
        DONE_AFTER
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(READER_DONE.load(Ordering::SeqCst));
    }
    vTaskDelay(20);
    vTaskEndScheduler();
}

fn run(trigger: usize) {
    let handle = xStreamBufferCreate(16, trigger);
    assert!(!handle.is_null());
    BUF.store(handle, Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(reader),
            c"reader".as_ptr(),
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
            c"writer".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
}

#[test]
fn task_send_wakes_reader_on_fourth_byte_with_trigger_four() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    run(4);
    assert_eq!(
        *DONE_AFTER.lock().unwrap_or_else(|e| e.into_inner()),
        vec![false, false, false, true]
    );
    assert_eq!(READ_COUNT.load(Ordering::SeqCst), 4);
    assert_eq!(*READ_BYTES.lock().unwrap_or_else(|e| e.into_inner()), vec![1, 2, 3, 4]);
}

#[test]
fn interrupt_send_wakes_reader_on_fourth_byte_with_trigger_four() {
    let _guard = test_lock();
    reset_marks();
    USE_ISR.store(true, Ordering::SeqCst);
    set_preemption(true);
    run(4);
    assert_eq!(
        *DONE_AFTER.lock().unwrap_or_else(|e| e.into_inner()),
        vec![false, false, false, true]
    );
    assert_eq!(READ_COUNT.load(Ordering::SeqCst), 4);
    assert_eq!(*READ_BYTES.lock().unwrap_or_else(|e| e.into_inner()), vec![1, 2, 3, 4]);
}

#[test]
fn trigger_one_wakes_reader_on_first_byte() {
    let _guard = test_lock();
    reset_marks();
    BYTES_TO_SEND.store(1, Ordering::SeqCst);
    set_preemption(true);
    run(1);
    assert_eq!(*DONE_AFTER.lock().unwrap_or_else(|e| e.into_inner()), vec![true]);
    assert_eq!(READ_COUNT.load(Ordering::SeqCst), 1);
}

#[test]
fn bytes_below_trigger_leave_reader_blocked_until_timeout() {
    let _guard = test_lock();
    reset_marks();
    BYTES_TO_SEND.store(2, Ordering::SeqCst);
    READ_WAIT.store(5, Ordering::SeqCst);
    set_preemption(true);
    run(4);
    assert_eq!(
        *DONE_AFTER.lock().unwrap_or_else(|e| e.into_inner()),
        vec![false, false]
    );
    assert_eq!(READ_TICK.load(Ordering::SeqCst), 5, "reader returns at its timeout");
    assert_eq!(
        READ_COUNT.load(Ordering::SeqCst),
        2,
        "the stored bytes are read after the timeout"
    );
}
