//! Host verification for SRS-BUF-006, written from the requirement text and STD-BUF-006.
//!
//! @relation(SRS-BUF-006)
//!
//! SRS-BUF-006: The OxideRTOS CSCI shall complete a send or receive wait on a stream buffer or message buffer when
//! the counterpart operation makes the waited space or data available, including the send-complete and
//! receive-complete behavior the FreeRTOS Kernel V11.3.3 reference describes.

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU32, AtomicUsize, Ordering};
use oxide_rtos::{
    pdFALSE, pdPASS, pdTRUE, set_preemption, test_lock, vPortSimulateInterruptEnter, vPortSimulateInterruptExit,
    vTaskDelay, vTaskEndScheduler, vTaskStartScheduler, xMessageBufferCreate, xMessageBufferReceive,
    xMessageBufferSend, xStreamBufferCreate, xStreamBufferReceive, xStreamBufferReceiveFromISR, xStreamBufferSend,
    xStreamBufferSendFromISR, xTaskCreate, xTaskGetTickCount, BaseType_t,
};

const WAIT: u32 = 20;

static BUF: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static MESSAGE: AtomicBool = AtomicBool::new(false);
static USE_ISR: AtomicBool = AtomicBool::new(false);
static WAITER_COUNT: AtomicUsize = AtomicUsize::new(usize::MAX);
static WAITER_TICK: AtomicU32 = AtomicU32::new(u32::MAX);
static ACTION_TICK: AtomicU32 = AtomicU32::new(u32::MAX);
static WAITER_DONE_BEFORE_ACTION: AtomicBool = AtomicBool::new(true);
static WAITER_DONE_AFTER_ACTION: AtomicBool = AtomicBool::new(false);
static WAITER_DONE: AtomicBool = AtomicBool::new(false);
static WOKEN: AtomicI32 = AtomicI32::new(-99);
static FULL_ISR_SEND: AtomicUsize = AtomicUsize::new(usize::MAX);
static FULL_ISR_TICKS: AtomicU32 = AtomicU32::new(u32::MAX);

fn reset_marks(message: bool, isr: bool) {
    MESSAGE.store(message, Ordering::SeqCst);
    USE_ISR.store(isr, Ordering::SeqCst);
    WAITER_COUNT.store(usize::MAX, Ordering::SeqCst);
    WAITER_TICK.store(u32::MAX, Ordering::SeqCst);
    ACTION_TICK.store(u32::MAX, Ordering::SeqCst);
    WAITER_DONE_BEFORE_ACTION.store(true, Ordering::SeqCst);
    WAITER_DONE_AFTER_ACTION.store(false, Ordering::SeqCst);
    WAITER_DONE.store(false, Ordering::SeqCst);
    WOKEN.store(-99, Ordering::SeqCst);
    FULL_ISR_SEND.store(usize::MAX, Ordering::SeqCst);
    FULL_ISR_TICKS.store(u32::MAX, Ordering::SeqCst);
}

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

fn finish_waiter(n: usize) {
    WAITER_TICK.store(xTaskGetTickCount(), Ordering::SeqCst);
    WAITER_COUNT.store(n, Ordering::SeqCst);
    WAITER_DONE.store(true, Ordering::SeqCst);
    // The counterpart task ends the run.
    vTaskDelay(100);
}

extern "C" fn blocked_reader(_arg: *mut c_void) {
    let mut out = [0u8; 16];
    let n = recv(&mut out, WAIT);
    finish_waiter(n);
}

extern "C" fn sender(_arg: *mut c_void) {
    vTaskDelay(2);
    WAITER_DONE_BEFORE_ACTION.store(WAITER_DONE.load(Ordering::SeqCst), Ordering::SeqCst);
    ACTION_TICK.store(xTaskGetTickCount(), Ordering::SeqCst);
    let data = [0x11u8, 0x22, 0x33];
    if USE_ISR.load(Ordering::SeqCst) {
        let mut woken: BaseType_t = pdFALSE;
        vPortSimulateInterruptEnter();
        let _ = xStreamBufferSendFromISR(BUF.load(Ordering::SeqCst), data.as_ptr().cast(), data.len(), &mut woken);
        WOKEN.store(woken, Ordering::SeqCst);
        vPortSimulateInterruptExit();
    } else {
        let _ = send(&data, 0);
    }
    WAITER_DONE_AFTER_ACTION.store(WAITER_DONE.load(Ordering::SeqCst), Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn blocked_writer(_arg: *mut c_void) {
    // The buffer was filled before the scheduler started.
    let n = send(&[0x44, 0x55], WAIT);
    finish_waiter(n);
}

extern "C" fn receiver(_arg: *mut c_void) {
    vTaskDelay(2);
    WAITER_DONE_BEFORE_ACTION.store(WAITER_DONE.load(Ordering::SeqCst), Ordering::SeqCst);
    ACTION_TICK.store(xTaskGetTickCount(), Ordering::SeqCst);
    let mut out = [0u8; 16];
    if USE_ISR.load(Ordering::SeqCst) {
        let mut woken: BaseType_t = pdFALSE;
        vPortSimulateInterruptEnter();
        let _ = xStreamBufferReceiveFromISR(
            BUF.load(Ordering::SeqCst),
            out.as_mut_ptr().cast(),
            out.len(),
            &mut woken,
        );
        WOKEN.store(woken, Ordering::SeqCst);
        vPortSimulateInterruptExit();
    } else {
        let _ = recv(&mut out, 0);
    }
    WAITER_DONE_AFTER_ACTION.store(WAITER_DONE.load(Ordering::SeqCst), Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn isr_send_on_full(_arg: *mut c_void) {
    let data = [0x66u8; 4];
    let mut woken: BaseType_t = pdFALSE;
    let start = xTaskGetTickCount();
    vPortSimulateInterruptEnter();
    let n = xStreamBufferSendFromISR(BUF.load(Ordering::SeqCst), data.as_ptr().cast(), data.len(), &mut woken);
    vPortSimulateInterruptExit();
    FULL_ISR_SEND.store(n, Ordering::SeqCst);
    FULL_ISR_TICKS.store(xTaskGetTickCount() - start, Ordering::SeqCst);
    vTaskEndScheduler();
}

fn create(message: bool, capacity: usize) {
    let handle = if message {
        xMessageBufferCreate(capacity)
    } else {
        xStreamBufferCreate(capacity, 1)
    };
    assert!(!handle.is_null());
    BUF.store(handle, Ordering::SeqCst);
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

fn check_completed_on_counterpart(expected_count: usize) {
    assert!(
        !WAITER_DONE_BEFORE_ACTION.load(Ordering::SeqCst),
        "waiter still blocked before the counterpart"
    );
    assert!(
        WAITER_DONE_AFTER_ACTION.load(Ordering::SeqCst),
        "waiter completed on the counterpart operation"
    );
    assert_eq!(
        WAITER_TICK.load(Ordering::SeqCst),
        ACTION_TICK.load(Ordering::SeqCst),
        "completed without timeout"
    );
    assert_eq!(WAITER_COUNT.load(Ordering::SeqCst), expected_count);
}

fn reader_case(message: bool, isr: bool) {
    let _guard = test_lock();
    reset_marks(message, isr);
    set_preemption(true);
    create(message, 16);
    spawn(blocked_reader, 2);
    spawn(sender, 1);
    vTaskStartScheduler();
    check_completed_on_counterpart(3);
}

fn writer_case(message: bool, isr: bool) {
    let _guard = test_lock();
    reset_marks(message, isr);
    set_preemption(true);
    // Stream capacity 4 holds 4 bytes. The message buffer is sized to hold one 2-byte message only.
    let capacity = if message {
        2 + core::mem::size_of::<usize>() + 1
    } else {
        4
    };
    create(message, capacity);
    if message {
        assert_eq!(
            xMessageBufferSend(BUF.load(Ordering::SeqCst), [1u8, 2].as_ptr().cast(), 2, 0),
            2
        );
    } else {
        assert_eq!(
            xStreamBufferSend(BUF.load(Ordering::SeqCst), [1u8, 2, 3, 4].as_ptr().cast(), 4, 0),
            4
        );
    }
    spawn(blocked_writer, 2);
    spawn(receiver, 1);
    vTaskStartScheduler();
    check_completed_on_counterpart(2);
}

#[test]
fn stream_task_send_completes_blocked_reader() {
    reader_case(false, false);
}

#[test]
fn stream_task_receive_completes_blocked_writer() {
    writer_case(false, false);
}

#[test]
fn message_task_send_completes_blocked_reader() {
    reader_case(true, false);
}

#[test]
fn message_task_receive_completes_blocked_writer() {
    writer_case(true, false);
}

#[test]
fn stream_interrupt_send_completes_blocked_reader_and_reports_woken() {
    reader_case(false, true);
    assert_eq!(WOKEN.load(Ordering::SeqCst), pdTRUE, "higher-priority reader woken");
}

#[test]
fn stream_interrupt_receive_completes_blocked_writer_and_reports_woken() {
    writer_case(false, true);
    assert_eq!(WOKEN.load(Ordering::SeqCst), pdTRUE, "higher-priority writer woken");
}

#[test]
fn interrupt_send_on_full_buffer_does_not_block() {
    let _guard = test_lock();
    reset_marks(false, true);
    set_preemption(true);
    create(false, 4);
    assert_eq!(
        xStreamBufferSend(BUF.load(Ordering::SeqCst), [1u8, 2, 3, 4].as_ptr().cast(), 4, 0),
        4
    );
    spawn(isr_send_on_full, 1);
    vTaskStartScheduler();
    assert_eq!(FULL_ISR_SEND.load(Ordering::SeqCst), 0, "no space, no bytes");
    assert_eq!(
        FULL_ISR_TICKS.load(Ordering::SeqCst),
        0,
        "FromISR call returns without blocking"
    );
}
