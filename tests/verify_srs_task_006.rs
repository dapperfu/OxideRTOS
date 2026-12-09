//! Host verification for SRS-TASK-006, written from the requirement text and STD-TASK-006.
//!
//! @relation(SRS-TASK-006)
//!
//! SRS-TASK-006: The OxideRTOS CSCI shall, in xTaskDelayUntil, block the calling task until the absolute
//! time formed from the previous wake time and the period, return without blocking when that time is
//! already past, update the previous wake time, and remain correct across tick-count overflow, as the
//! FreeRTOS Kernel V11.3.3 reference describes.
//!
//! The host tick starts at zero and has no control to start it near its maximum, so overflow is exercised
//! through previous wake times on the far side of the wrap. The 16-bit tick image of STD-TASK-006 is not
//! built on the host.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static WAKES: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
static RESULT: AtomicI32 = AtomicI32::new(-9);
static PREVIOUS: AtomicU32 = AtomicU32::new(0);
static BEFORE: AtomicU32 = AtomicU32::new(0);
static AFTER: AtomicU32 = AtomicU32::new(0);
static STATE: AtomicU32 = AtomicU32::new(u32::MAX);
static OTHER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

fn clear() {
    for slot in &WAKES {
        slot.store(0, SeqCst);
    }
    RESULT.store(-9, SeqCst);
    PREVIOUS.store(0, SeqCst);
    BEFORE.store(0, SeqCst);
    AFTER.store(0, SeqCst);
    STATE.store(u32::MAX, SeqCst);
    OTHER.store(core::ptr::null_mut(), SeqCst);
}

fn spawn(entry: extern "C" fn(*mut c_void), label: &CStr, priority: u32) -> TaskHandle_t {
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(
            Some(entry),
            label.as_ptr(),
            2048,
            core::ptr::null_mut(),
            priority,
            &mut handle
        ),
        pdPASS
    );
    handle
}

extern "C" fn periodic(_arg: *mut c_void) {
    let mut previous = xTaskGetTickCount();
    WAKES[0].store(previous, SeqCst);
    for slot in &WAKES[1..] {
        // Work inside the period must not shift the phase.
        xPortSysTickHandler();
        xPortSysTickHandler();
        let code = xTaskDelayUntil(&mut previous, 10);
        if code != pdTRUE {
            RESULT.store(code, SeqCst);
        }
        slot.store(xTaskGetTickCount(), SeqCst);
        PREVIOUS.store(previous, SeqCst);
    }
    vTaskEndScheduler();
}

#[test]
fn wakes_are_one_period_apart() {
    let _guard = test_lock();
    clear();
    spawn(periodic, c"periodic", 1);
    vTaskStartScheduler();
    let start = WAKES[0].load(SeqCst);
    assert_eq!(WAKES[1].load(SeqCst), start + 10);
    assert_eq!(WAKES[2].load(SeqCst), start + 20);
    assert_eq!(WAKES[3].load(SeqCst), start + 30);
    assert_eq!(PREVIOUS.load(SeqCst), start + 30);
    assert_eq!(RESULT.load(SeqCst), -9);
}

extern "C" fn already_past(_arg: *mut c_void) {
    vTaskDelay(30);
    let now = xTaskGetTickCount();
    let mut previous = now - 20;
    BEFORE.store(now, SeqCst);
    RESULT.store(xTaskDelayUntil(&mut previous, 10), SeqCst);
    AFTER.store(xTaskGetTickCount(), SeqCst);
    PREVIOUS.store(previous, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn already_past_time_returns_without_blocking_and_updates_previous() {
    let _guard = test_lock();
    clear();
    spawn(already_past, c"past", 1);
    vTaskStartScheduler();
    let now = BEFORE.load(SeqCst);
    assert_eq!(RESULT.load(SeqCst), pdFALSE);
    assert_eq!(AFTER.load(SeqCst), now);
    assert_eq!(PREVIOUS.load(SeqCst), now - 10);
}

extern "C" fn exactly_now(_arg: *mut c_void) {
    vTaskDelay(30);
    let now = xTaskGetTickCount();
    let mut previous = now - 10;
    BEFORE.store(now, SeqCst);
    RESULT.store(xTaskDelayUntil(&mut previous, 10), SeqCst);
    AFTER.store(xTaskGetTickCount(), SeqCst);
    PREVIOUS.store(previous, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn wake_time_equal_to_now_does_not_block() {
    let _guard = test_lock();
    clear();
    spawn(exactly_now, c"now", 1);
    vTaskStartScheduler();
    let now = BEFORE.load(SeqCst);
    assert_eq!(RESULT.load(SeqCst), pdFALSE);
    assert_eq!(AFTER.load(SeqCst), now);
    assert_eq!(PREVIOUS.load(SeqCst), now);
}

extern "C" fn tick_wrapped_since_previous(_arg: *mut c_void) {
    vTaskDelay(5);
    // The previous wake was three ticks before the wrap, so the tick has overflowed since then.
    let mut previous = TickType_t::MAX - 2;
    BEFORE.store(xTaskGetTickCount(), SeqCst);
    RESULT.store(xTaskDelayUntil(&mut previous, 10), SeqCst);
    AFTER.store(xTaskGetTickCount(), SeqCst);
    PREVIOUS.store(previous, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn previous_wake_before_the_wrap_blocks_until_the_wrapped_time() {
    let _guard = test_lock();
    clear();
    spawn(tick_wrapped_since_previous, c"wrap1", 1);
    vTaskStartScheduler();
    assert_eq!(BEFORE.load(SeqCst), 5);
    assert_eq!(RESULT.load(SeqCst), pdTRUE);
    assert_eq!(AFTER.load(SeqCst), 7);
    assert_eq!(PREVIOUS.load(SeqCst), 7);
}

extern "C" fn tick_wrapped_and_past(_arg: *mut c_void) {
    vTaskDelay(9);
    // Previous wake before the wrap, wake time 7, and the tick is already 9: already past.
    let mut previous = TickType_t::MAX - 2;
    BEFORE.store(xTaskGetTickCount(), SeqCst);
    RESULT.store(xTaskDelayUntil(&mut previous, 10), SeqCst);
    AFTER.store(xTaskGetTickCount(), SeqCst);
    PREVIOUS.store(previous, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn wrapped_wake_time_already_past_does_not_block() {
    let _guard = test_lock();
    clear();
    spawn(tick_wrapped_and_past, c"wrap2", 1);
    vTaskStartScheduler();
    assert_eq!(BEFORE.load(SeqCst), 9);
    assert_eq!(RESULT.load(SeqCst), pdFALSE);
    assert_eq!(AFTER.load(SeqCst), 9);
    assert_eq!(PREVIOUS.load(SeqCst), 7);
}

extern "C" fn wake_time_wraps(_arg: *mut c_void) {
    vTaskDelay(5);
    // The tick has not wrapped, but previous plus the period does: the wake is after the wrap.
    let mut previous = 3;
    BEFORE.store(xTaskGetTickCount(), SeqCst);
    RESULT.store(xTaskDelayUntil(&mut previous, TickType_t::MAX), SeqCst);
    AFTER.store(xTaskGetTickCount(), SeqCst);
    PREVIOUS.store(previous, SeqCst);
}

extern "C" fn wrap_watcher(_arg: *mut c_void) {
    for _ in 0..50 {
        xPortSysTickHandler();
    }
    STATE.store(eTaskGetState(OTHER.load(SeqCst)) as u32, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn wake_time_past_the_wrap_keeps_the_task_blocked() {
    let _guard = test_lock();
    clear();
    let waiter = spawn(wake_time_wraps, c"wrap3", 2);
    OTHER.store(waiter, SeqCst);
    spawn(wrap_watcher, c"watch", 1);
    vTaskStartScheduler();
    assert_eq!(BEFORE.load(SeqCst), 5);
    assert_eq!(STATE.load(SeqCst), eTaskState::eBlocked as u32);
    assert_eq!(RESULT.load(SeqCst), -9);
}
