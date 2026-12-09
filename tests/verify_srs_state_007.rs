//! Host verification for SRS-STATE-007, written from the requirement text and STD-STATE-007.
//!
//! @relation(SRS-STATE-007)
//!
//! SRS-STATE-007: The OxideRTOS CSCI shall limit a blocking wait to the tick count the caller supplies and
//! return the timeout result the FreeRTOS Kernel V11.3.3 reference defines for that service when the wait
//! expires.
//!
//! The rationale gives portMAX_DELAY its wait-forever meaning, since INCLUDE_vTaskSuspend equals 1.
//! The host tick starts at zero with no control to place it near its maximum, so a wait that crosses the
//! tick-count wrap is not exercised here.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static QUEUE: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static SEM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static WAITER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static CODE: AtomicI32 = AtomicI32::new(-9);
static SEM_CODE: AtomicI32 = AtomicI32::new(-9);
static ELAPSED: AtomicU32 = AtomicU32::new(u32::MAX);
static SEM_ELAPSED: AtomicU32 = AtomicU32::new(u32::MAX);
static STATE: AtomicU32 = AtomicU32::new(u32::MAX);
static ITEM: AtomicU32 = AtomicU32::new(0);

fn clear() {
    CODE.store(-9, SeqCst);
    SEM_CODE.store(-9, SeqCst);
    ELAPSED.store(u32::MAX, SeqCst);
    SEM_ELAPSED.store(u32::MAX, SeqCst);
    STATE.store(u32::MAX, SeqCst);
    ITEM.store(0, SeqCst);
    QUEUE.store(xQueueCreate(1, 4), SeqCst);
    SEM.store(xSemaphoreCreateBinary(), SeqCst);
}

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

extern "C" fn timed_waits(_arg: *mut c_void) {
    let mut item = 0u32;
    let start = xTaskGetTickCount();
    CODE.store(xQueueReceive(QUEUE.load(SeqCst), (&raw mut item).cast(), 8), SeqCst);
    ELAPSED.store(xTaskGetTickCount() - start, SeqCst);
    let start = xTaskGetTickCount();
    SEM_CODE.store(xSemaphoreTake(SEM.load(SeqCst), 1), SeqCst);
    SEM_ELAPSED.store(xTaskGetTickCount() - start, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn expired_waits_return_the_timeout_result_after_the_given_ticks() {
    let _guard = test_lock();
    clear();
    spawn(timed_waits, c"timed", 1);
    vTaskStartScheduler();
    assert_eq!(CODE.load(SeqCst), errQUEUE_EMPTY);
    assert_eq!(ELAPSED.load(SeqCst), 8);
    assert_eq!(SEM_CODE.load(SeqCst), pdFALSE);
    assert_eq!(SEM_ELAPSED.load(SeqCst), 1);
}

extern "C" fn zero_wait(_arg: *mut c_void) {
    let mut item = 0u32;
    let start = xTaskGetTickCount();
    CODE.store(xQueueReceive(QUEUE.load(SeqCst), (&raw mut item).cast(), 0), SeqCst);
    ELAPSED.store(xTaskGetTickCount() - start, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn zero_wait_returns_the_timeout_result_at_once() {
    let _guard = test_lock();
    clear();
    spawn(zero_wait, c"zero", 1);
    vTaskStartScheduler();
    assert_eq!(CODE.load(SeqCst), errQUEUE_EMPTY);
    assert_eq!(ELAPSED.load(SeqCst), 0);
}

extern "C" fn forever_wait(_arg: *mut c_void) {
    let mut item = 0u32;
    CODE.store(
        xQueueReceive(QUEUE.load(SeqCst), (&raw mut item).cast(), portMAX_DELAY),
        SeqCst,
    );
    ITEM.store(item, SeqCst);
    vTaskEndScheduler();
}

extern "C" fn late_sender(_arg: *mut c_void) {
    for _ in 0..500 {
        xPortSysTickHandler();
    }
    STATE.store(eTaskGetState(WAITER.load(SeqCst)) as u32, SeqCst);
    let item = 77u32;
    let _ = xQueueSend(QUEUE.load(SeqCst), (&raw const item).cast(), 0);
}

#[test]
fn max_delay_waits_past_any_tick_count_until_the_item_arrives() {
    let _guard = test_lock();
    clear();
    let waiter = spawn(forever_wait, c"forever", 2);
    WAITER.store(waiter, SeqCst);
    spawn(late_sender, c"sender", 1);
    vTaskStartScheduler();
    assert_eq!(STATE.load(SeqCst), eTaskState::eBlocked as u32);
    assert_eq!(CODE.load(SeqCst), pdPASS);
    assert_eq!(ITEM.load(SeqCst), 77);
}

extern "C" fn early_sender(_arg: *mut c_void) {
    for _ in 0..3 {
        xPortSysTickHandler();
    }
    let item = 5u32;
    let _ = xQueueSend(QUEUE.load(SeqCst), (&raw const item).cast(), 0);
}

extern "C" fn bounded_wait(_arg: *mut c_void) {
    let mut item = 0u32;
    let start = xTaskGetTickCount();
    CODE.store(xQueueReceive(QUEUE.load(SeqCst), (&raw mut item).cast(), 8), SeqCst);
    ELAPSED.store(xTaskGetTickCount() - start, SeqCst);
    ITEM.store(item, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn a_wait_satisfied_before_the_limit_returns_early_with_the_item() {
    let _guard = test_lock();
    clear();
    spawn(bounded_wait, c"bounded", 2);
    spawn(early_sender, c"sender", 1);
    vTaskStartScheduler();
    assert_eq!(CODE.load(SeqCst), pdPASS);
    assert_eq!(ITEM.load(SeqCst), 5);
    assert_eq!(ELAPSED.load(SeqCst), 3);
}

extern "C" fn delay_then_wait(_arg: *mut c_void) {
    let mut item = 0u32;
    vTaskDelay(2);
    let start = xTaskGetTickCount();
    CODE.store(xQueueReceive(QUEUE.load(SeqCst), (&raw mut item).cast(), 8), SeqCst);
    ELAPSED.store(xTaskGetTickCount() - start, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn a_timed_wait_right_after_a_delay_still_lasts_its_ticks() {
    let _guard = test_lock();
    clear();
    spawn(delay_then_wait, c"after", 1);
    vTaskStartScheduler();
    assert_eq!(CODE.load(SeqCst), errQUEUE_EMPTY);
    assert_eq!(ELAPSED.load(SeqCst), 8);
}
