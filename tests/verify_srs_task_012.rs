//! Host verification for SRS-TASK-012, written from the requirement text and STD-TASK-012.
//!
//! @relation(SRS-TASK-012)
//!
//! SRS-TASK-012: The OxideRTOS CSCI shall unblock a task from a temporal or object delay when
//! xTaskAbortDelay succeeds, returning the result the FreeRTOS Kernel V11.3.3 reference specifies.
//!
//! The rationale states the failure case: a task that is not blocked is left unchanged and the call
//! returns the failure result.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static TARGET: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static QUEUE: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static START: AtomicU32 = AtomicU32::new(0);
static WOKE: AtomicU32 = AtomicU32::new(u32::MAX);
static RESULT: AtomicI32 = AtomicI32::new(-9);
static SECOND: AtomicI32 = AtomicI32::new(-9);
static RECEIVE: AtomicI32 = AtomicI32::new(-9);
static STATE: AtomicU32 = AtomicU32::new(u32::MAX);

fn clear() {
    TARGET.store(core::ptr::null_mut(), SeqCst);
    START.store(0, SeqCst);
    WOKE.store(u32::MAX, SeqCst);
    RESULT.store(-9, SeqCst);
    SECOND.store(-9, SeqCst);
    RECEIVE.store(-9, SeqCst);
    STATE.store(u32::MAX, SeqCst);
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

extern "C" fn sleeper(_arg: *mut c_void) {
    START.store(xTaskGetTickCount(), SeqCst);
    vTaskDelay(50);
    WOKE.store(xTaskGetTickCount(), SeqCst);
}

extern "C" fn aborter(_arg: *mut c_void) {
    vTaskDelay(5);
    // The woken task has higher priority, so it runs inside this call and records its wake first.
    RESULT.store(xTaskAbortDelay(TARGET.load(SeqCst)), SeqCst);
    vTaskDelay(2);
    vTaskEndScheduler();
}

#[test]
fn aborting_a_temporal_delay_wakes_the_task_early_with_pass() {
    let _guard = test_lock();
    clear();
    let target = spawn(sleeper, c"sleeper", 2);
    TARGET.store(target, SeqCst);
    spawn(aborter, c"aborter", 1);
    vTaskStartScheduler();
    assert_eq!(RESULT.load(SeqCst), pdPASS);
    let woke = WOKE.load(SeqCst);
    assert_eq!(woke, START.load(SeqCst) + 5);
    assert!(woke - START.load(SeqCst) < 50);
}

extern "C" fn receiver(_arg: *mut c_void) {
    let mut item = 0u32;
    START.store(xTaskGetTickCount(), SeqCst);
    RECEIVE.store(xQueueReceive(QUEUE.load(SeqCst), (&raw mut item).cast(), 50), SeqCst);
    WOKE.store(xTaskGetTickCount(), SeqCst);
}

#[test]
fn aborting_an_object_wait_wakes_the_task_without_the_item() {
    let _guard = test_lock();
    clear();
    QUEUE.store(xQueueCreate(1, 4), SeqCst);
    let target = spawn(receiver, c"receiver", 2);
    TARGET.store(target, SeqCst);
    spawn(aborter, c"aborter", 1);
    vTaskStartScheduler();
    assert_eq!(RESULT.load(SeqCst), pdPASS);
    assert_eq!(RECEIVE.load(SeqCst), errQUEUE_EMPTY);
    assert_eq!(WOKE.load(SeqCst), START.load(SeqCst) + 5);
}

extern "C" fn ready_target(_arg: *mut c_void) {
    vTaskDelay(portMAX_DELAY);
}

extern "C" fn abort_unblocked(_arg: *mut c_void) {
    let target = TARGET.load(SeqCst);
    // The target is ready, not blocked.
    RESULT.store(xTaskAbortDelay(target), SeqCst);
    STATE.store(eTaskGetState(target) as u32, SeqCst);
    // The caller is running, not blocked.
    SECOND.store(xTaskAbortDelay(xTaskGetCurrentTaskHandle()), SeqCst);
    vTaskEndScheduler();
}

#[test]
fn aborting_a_task_that_is_not_blocked_fails_and_leaves_it_unchanged() {
    let _guard = test_lock();
    clear();
    spawn(abort_unblocked, c"aborter", 2);
    let target = spawn(ready_target, c"ready", 1);
    TARGET.store(target, SeqCst);
    vTaskStartScheduler();
    assert_eq!(RESULT.load(SeqCst), pdFAIL);
    assert_eq!(STATE.load(SeqCst), eTaskState::eReady as u32);
    assert_eq!(SECOND.load(SeqCst), pdFAIL);
}

extern "C" fn self_suspender(_arg: *mut c_void) {
    vTaskSuspend(core::ptr::null_mut());
    WOKE.store(1, SeqCst);
}

extern "C" fn abort_suspended(_arg: *mut c_void) {
    let target = TARGET.load(SeqCst);
    RESULT.store(xTaskAbortDelay(target), SeqCst);
    STATE.store(eTaskGetState(target) as u32, SeqCst);
    vTaskDelay(3);
    vTaskEndScheduler();
}

#[test]
fn aborting_a_suspended_task_fails_and_leaves_it_suspended() {
    let _guard = test_lock();
    clear();
    let target = spawn(self_suspender, c"suspended", 2);
    TARGET.store(target, SeqCst);
    spawn(abort_suspended, c"aborter", 1);
    vTaskStartScheduler();
    assert_eq!(RESULT.load(SeqCst), pdFAIL);
    assert_eq!(STATE.load(SeqCst), eTaskState::eSuspended as u32);
    assert_eq!(WOKE.load(SeqCst), u32::MAX);
}
