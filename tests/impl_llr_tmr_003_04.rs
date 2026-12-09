//! Host checks written from the text of LLR-TMR-003-04.
//!
//! @relation(LLR-TMR-003-04)

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, AtomicUsize, Ordering};
#[allow(unused_imports)]
use oxide_rtos::{
    pdFALSE, pdPASS, pdTRUE, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate,
    xTaskGetTickCount, xTimerChangePeriod, xTimerCreate, xTimerDelete, xTimerReset, xTimerStart, xTimerStop,
    TimerHandle_t,
};

/// Tick of each callback, in order.
static FIRED: [AtomicU32; 16] = [const { AtomicU32::new(0) }; 16];
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// Tick at which the command under test was sent.
static SENT: AtomicU32 = AtomicU32::new(0);
static CODE: AtomicI32 = AtomicI32::new(-1);
static TIMER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

extern "C" fn callback(_timer: TimerHandle_t) {
    let index = COUNT.fetch_add(1, Ordering::SeqCst);
    if index < FIRED.len() {
        FIRED[index].store(xTaskGetTickCount(), Ordering::SeqCst);
    }
}

fn fired(index: usize) -> u32 {
    FIRED[index].load(Ordering::SeqCst)
}

fn count() -> usize {
    COUNT.load(Ordering::SeqCst)
}

fn timer() -> TimerHandle_t {
    TIMER.load(Ordering::SeqCst) as TimerHandle_t
}

fn send(code: oxide_rtos::BaseType_t) {
    CODE.store(code, Ordering::SeqCst);
}

extern "C" fn driver(_arg: *mut c_void) {
    vTaskDelay(5);
    SENT.store(xTaskGetTickCount(), Ordering::SeqCst);
    send(xTimerChangePeriod(timer(), 8, 0));
    vTaskDelay(30);
    vTaskEndScheduler();
}

#[test]
fn command_returns_the_queue_result_and_takes_effect() {
    let _guard = test_lock();
    COUNT.store(0, Ordering::SeqCst);
    CODE.store(-1, Ordering::SeqCst);
    let handle = xTimerCreate(c"tmr".as_ptr(), 4, pdTRUE, core::ptr::null_mut(), Some(callback));
    assert!(!handle.is_null());
    TIMER.store(handle, Ordering::SeqCst);
    assert_eq!(xTimerStart(handle, 0), pdPASS);
    let code = xTaskCreate(
        Some(driver),
        c"drv".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(CODE.load(Ordering::SeqCst), pdPASS);
    let sent = SENT.load(Ordering::SeqCst);
    let _ = sent;
    // First callback on the 4-tick period, then callbacks 8 ticks apart after the change at tick 5.
    assert_eq!(sent, 5);
    assert!(count() >= 4, "count {}", count());
    assert_eq!(fired(0), 4);
    assert_eq!(fired(1), sent + 8);
    assert_eq!(fired(2) - fired(1), 8);
    assert_eq!(fired(3) - fired(2), 8);
}
