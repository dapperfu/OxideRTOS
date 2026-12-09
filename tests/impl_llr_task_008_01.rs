//! Host checks written from the text of LLR-TASK-008-01.
//!
//! @relation(LLR-TASK-008-01)

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, set_preemption, test_lock, uxTaskPriorityGet, vTaskEndScheduler, vTaskPrioritySet, vTaskStartScheduler,
    xSemaphoreCreateMutex, xSemaphoreGive, xSemaphoreTake, xTaskCreate, TaskHandle_t,
};

static ORDER: AtomicU32 = AtomicU32::new(0);
static SEEN: AtomicU32 = AtomicU32::new(0);
static OTHER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

fn spawn(entry: extern "C" fn(*mut c_void), priority: u32, handle: *mut TaskHandle_t) {
    let code = xTaskCreate(
        Some(entry),
        c"t".as_ptr(),
        2048,
        core::ptr::null_mut(),
        priority,
        handle,
    );
    assert_eq!(code, pdPASS);
}

/// Append a digit to the run-order record.
fn note(step: u32) {
    let order = ORDER.load(Ordering::SeqCst);
    ORDER.store(order * 10 + step, Ordering::SeqCst);
}

extern "C" fn raised(_arg: *mut c_void) {
    note(2);
    vTaskEndScheduler();
}

extern "C" fn raiser(_arg: *mut c_void) {
    note(1);
    vTaskPrioritySet(OTHER.load(Ordering::SeqCst) as TaskHandle_t, 3);
    note(3);
    vTaskEndScheduler();
}

#[test]
fn raising_a_ready_task_above_the_caller_runs_it_after_the_set() {
    let _guard = test_lock();
    set_preemption(true);
    ORDER.store(0, Ordering::SeqCst);
    let mut other: TaskHandle_t = core::ptr::null_mut();
    spawn(raised, 1, &mut other);
    OTHER.store(other, Ordering::SeqCst);
    spawn(raiser, 2, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(ORDER.load(Ordering::SeqCst), 12);
}

extern "C" fn lower_waiter(_arg: *mut c_void) {
    note(2);
    vTaskEndScheduler();
}

extern "C" fn self_lowerer(_arg: *mut c_void) {
    note(1);
    vTaskPrioritySet(core::ptr::null_mut(), 0);
    note(3);
    vTaskEndScheduler();
}

#[test]
fn null_handle_changes_the_caller_and_switches_when_required() {
    let _guard = test_lock();
    set_preemption(true);
    ORDER.store(0, Ordering::SeqCst);
    let mut lowered: TaskHandle_t = core::ptr::null_mut();
    spawn(self_lowerer, 2, &mut lowered);
    spawn(lower_waiter, 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(ORDER.load(Ordering::SeqCst), 12);
    assert_eq!(uxTaskPriorityGet(lowered), 0);
}

extern "C" fn holder_lowers_itself(_arg: *mut c_void) {
    let mutex = xSemaphoreCreateMutex();
    assert_eq!(xSemaphoreTake(mutex, 0), pdPASS);
    vTaskPrioritySet(core::ptr::null_mut(), 1);
    SEEN.store(uxTaskPriorityGet(core::ptr::null_mut()) as u32, Ordering::SeqCst);
    let _ = xSemaphoreGive(mutex);
    vTaskEndScheduler();
}

#[test]
fn mutex_holder_without_an_inherited_priority_takes_the_new_priority() {
    let _guard = test_lock();
    set_preemption(true);
    SEEN.store(99, Ordering::SeqCst);
    spawn(holder_lowers_itself, 3, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(SEEN.load(Ordering::SeqCst), 1);
}
