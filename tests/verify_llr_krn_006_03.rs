//! Host verification for LLR-KRN-006-03, written from the requirement text and STD-KRN-006-03.
//!
//! @relation(LLR-KRN-006-03)
//!
//! LLR-KRN-006-03: When configUSE_TICK_HOOK enables it, the OxideRTOS CSCI shall call the tick hook from
//! tick processing, as the FreeRTOS Kernel V11.3.3 reference describes.
//!
//! The tick-hook pin period of STD-KRN-006-03 is shown as one hook call per tick. The period in
//! milliseconds against configTICK_RATE_HZ needs target hardware.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static HOOKS: AtomicU32 = AtomicU32::new(u32::MAX);
static TICKS: AtomicU32 = AtomicU32::new(u32::MAX);
static IDLE_HOOKS: AtomicU32 = AtomicU32::new(u32::MAX);
static IDLE_TICKS: AtomicU32 = AtomicU32::new(u32::MAX);

fn spawn(entry: extern "C" fn(*mut c_void), label: &CStr, priority: u32) -> TaskHandle_t {
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(
            Some(entry),
            label.as_ptr(),
            1024,
            core::ptr::null_mut(),
            priority,
            &mut handle
        ),
        pdPASS
    );
    handle
}

extern "C" fn ticker(_arg: *mut c_void) {
    let hooks = TICK_HITS.load(SeqCst);
    let tick = xTaskGetTickCount();
    for _ in 0..10 {
        xPortSysTickHandler();
    }
    HOOKS.store(TICK_HITS.load(SeqCst) - hooks, SeqCst);
    TICKS.store(xTaskGetTickCount() - tick, SeqCst);
    let hooks = TICK_HITS.load(SeqCst);
    let tick = xTaskGetTickCount();
    vTaskDelay(10);
    IDLE_HOOKS.store(TICK_HITS.load(SeqCst) - hooks, SeqCst);
    IDLE_TICKS.store(xTaskGetTickCount() - tick, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn the_tick_hook_runs_once_per_tick() {
    let _guard = test_lock();
    assert_eq!(configUSE_TICK_HOOK, 1);
    spawn(ticker, c"ticker", 1);
    vTaskStartScheduler();
    assert_eq!(TICKS.load(SeqCst), 10);
    assert_eq!(HOOKS.load(SeqCst), 10);
    assert_eq!(IDLE_TICKS.load(SeqCst), 10);
    assert_eq!(IDLE_HOOKS.load(SeqCst), 10);
}
