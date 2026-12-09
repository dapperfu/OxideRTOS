//! Host verification for LLR-TASK-008-01, written from the requirement text and STD-TASK-008-01.
//!
//! @relation(LLR-TASK-008-01)
//!
//! LLR-TASK-008-01: The OxideRTOS CSCI shall set a task priority with vTaskPrioritySet, treating a null
//! handle as the calling task, as the FreeRTOS Kernel V11.3.3 reference describes.
//!
//! The effect of each set is observed through scheduling order only, without uxTaskPriorityGet.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static LOG: [AtomicU32; 32] = [const { AtomicU32::new(0) }; 32];
static LEN: AtomicU32 = AtomicU32::new(0);
static OTHER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

fn note(value: u32) {
    let index = LEN.fetch_add(1, SeqCst) as usize;
    if index < LOG.len() {
        LOG[index].store(value, SeqCst);
    }
}

fn notes() -> Vec<u32> {
    let count = (LEN.load(SeqCst) as usize).min(LOG.len());
    LOG[..count].iter().map(|slot| slot.load(SeqCst)).collect()
}

fn clear() {
    LEN.store(0, SeqCst);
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

extern "C" fn low_raises_medium(_arg: *mut c_void) {
    note(1);
    vTaskPrioritySet(OTHER.load(SeqCst), 2);
    note(3);
    vTaskEndScheduler();
}

extern "C" fn medium(_arg: *mut c_void) {
    note(2);
}

#[test]
fn raising_a_ready_task_above_the_running_task_runs_it_at_once() {
    let _guard = test_lock();
    clear();
    spawn(low_raises_medium, c"low", 1);
    let mid = spawn(medium, c"medium", 1);
    OTHER.store(mid, SeqCst);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2, 3]);
}

extern "C" fn high_lowers_self(_arg: *mut c_void) {
    note(1);
    vTaskPrioritySet(core::ptr::null_mut(), 1);
    note(3);
    vTaskEndScheduler();
}

extern "C" fn ready_low(_arg: *mut c_void) {
    note(2);
}

#[test]
fn null_handle_lowers_the_caller_below_a_ready_task() {
    let _guard = test_lock();
    clear();
    spawn(high_lowers_self, c"high", 3);
    spawn(ready_low, c"low", 2);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2, 3]);
}

extern "C" fn waker(_arg: *mut c_void) {
    vTaskDelay(3);
    note(2);
    vTaskEndScheduler();
}

extern "C" fn low_raises_self(_arg: *mut c_void) {
    vTaskPrioritySet(core::ptr::null_mut(), 3);
    // The priority-2 task wakes at tick 3, inside these ticks. Raised to 3, the caller keeps running.
    for _ in 0..6 {
        xPortSysTickHandler();
    }
    note(1);
    vTaskDelay(1);
    note(9);
}

#[test]
fn null_handle_raises_the_caller_above_a_task_that_becomes_ready() {
    let _guard = test_lock();
    clear();
    spawn(waker, c"medium", 2);
    spawn(low_raises_self, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2]);
}

extern "C" fn high_lowers_other(_arg: *mut c_void) {
    vTaskPrioritySet(OTHER.load(SeqCst), 1);
    // The lowered task, now below the priority-2 task, must not run while this task ticks.
    for _ in 0..4 {
        xPortSysTickHandler();
    }
    note(1);
    vTaskDelay(2);
    note(9);
}

extern "C" fn lowered(_arg: *mut c_void) {
    note(2);
    vTaskEndScheduler();
}

#[test]
fn lowering_a_ready_task_below_the_running_task_keeps_it_waiting() {
    let _guard = test_lock();
    clear();
    // Equal priority at first: with time slicing the other task would take a turn on a tick.
    spawn(high_lowers_other, c"ctl", 2);
    let other = spawn(lowered, c"lowered", 2);
    OTHER.store(other, SeqCst);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2]);
}
