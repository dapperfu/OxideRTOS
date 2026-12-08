//! Host development checks for the Kernel CSC, written from the Software Test Description
//! (`reqs/std/kernel.sdoc`).
//!
//! These checks run on the hosted build. They do not replace the bench procedure of the
//! Software Test Description, and they are not qualification evidence. Where a case uses
//! GPIO pins and a logic analyzer, these checks record tick counts and hook counts in
//! atomics instead. The toggling interrupt of a case is the tick source, entered through
//! `xPortSysTickHandler`.

use core::ffi::{c_char, c_void, CStr};
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, taskDISABLE_INTERRUPTS, taskENABLE_INTERRUPTS, test_lock, vTaskEndScheduler, vTaskEnterCritical,
    vTaskExitCritical, vTaskStartScheduler, xPortSysTickHandler, xTaskCreate, xTaskGetTickCount, TaskHandle_t,
    UBaseType_t, TICK_HITS,
};

const SLOTS: usize = 16;

/// Values a task records for the test function to judge after the scheduler returns.
static REC: [AtomicU32; SLOTS] = [const { AtomicU32::new(0) }; SLOTS];

fn clear_records() {
    for slot in &REC {
        slot.store(u32::MAX, Ordering::SeqCst);
    }
}

fn record(slot: usize, value: u32) {
    REC[slot].store(value, Ordering::SeqCst);
}

fn recorded(slot: usize) -> u32 {
    REC[slot].load(Ordering::SeqCst)
}

fn name(text: &CStr) -> *const c_char {
    text.as_ptr()
}

fn spawn(code: extern "C" fn(*mut c_void), text: &CStr, priority: UBaseType_t) -> TaskHandle_t {
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    let code = xTaskCreate(
        Some(code),
        name(text),
        2048,
        core::ptr::null_mut(),
        priority,
        &mut handle,
    );
    assert_eq!(code, pdPASS);
    handle
}

/// Raise the toggling interrupt `count` times.
fn raise_interrupt(count: u32) {
    for _ in 0..count {
        xPortSysTickHandler();
    }
}

fn tick_hits() -> u32 {
    TICK_HITS.load(Ordering::SeqCst)
}

extern "C" fn nested_critical_task(_arg: *mut c_void) {
    let ticks = xTaskGetTickCount();
    let hits = tick_hits();
    raise_interrupt(1);
    record(0, xTaskGetTickCount().wrapping_sub(ticks));
    record(1, tick_hits().wrapping_sub(hits));

    vTaskEnterCritical();
    let ticks = xTaskGetTickCount();
    let hits = tick_hits();
    raise_interrupt(3);
    record(2, xTaskGetTickCount().wrapping_sub(ticks));
    record(3, tick_hits().wrapping_sub(hits));

    vTaskEnterCritical();
    vTaskExitCritical();
    raise_interrupt(3);
    record(4, xTaskGetTickCount().wrapping_sub(ticks));
    record(5, tick_hits().wrapping_sub(hits));

    vTaskExitCritical();
    record(6, u32::from(xTaskGetTickCount() != ticks));
    let ticks = xTaskGetTickCount();
    let hits = tick_hits();
    raise_interrupt(1);
    record(7, xTaskGetTickCount().wrapping_sub(ticks));
    record(8, tick_hits().wrapping_sub(hits));
    vTaskEndScheduler();
}

/// STD-KRN-001: Nested critical section
/// @relation(SRS-KRN-001)
#[test]
fn std_krn_001_nested_critical_section() {
    let _guard = test_lock();
    clear_records();
    spawn(nested_critical_task, c"nest", 1);
    vTaskStartScheduler();
    // Before the first enter the interrupt is served.
    assert_eq!(recorded(0), 1);
    assert_eq!(recorded(1), 1);
    // The toggle stops at the first enter.
    assert_eq!(recorded(2), 0);
    assert_eq!(recorded(3), 0);
    // It stays stopped after the inner exit.
    assert_eq!(recorded(4), 0);
    assert_eq!(recorded(5), 0);
    // It resumes after the outer exit.
    assert_eq!(recorded(6), 1);
    assert_eq!(recorded(7), 1);
    assert_eq!(recorded(8), 1);
}

extern "C" fn unmatched_exit_task(_arg: *mut c_void) {
    taskDISABLE_INTERRUPTS();
    let ticks = xTaskGetTickCount();
    vTaskExitCritical();
    raise_interrupt(2);
    record(0, xTaskGetTickCount().wrapping_sub(ticks));
    taskENABLE_INTERRUPTS();
    record(1, u32::from(xTaskGetTickCount() != ticks));
    vTaskEndScheduler();
}

/// STD-KRN-001: Nested critical section
/// @relation(SRS-KRN-001)
///
/// Abnormal input: an exit that matches no enter leaves interrupts masked.
#[test]
fn std_krn_001_exit_without_enter_does_not_unmask() {
    let _guard = test_lock();
    clear_records();
    spawn(unmatched_exit_task, c"stray", 1);
    vTaskStartScheduler();
    assert_eq!(recorded(0), 0);
    assert_eq!(recorded(1), 1);
}

extern "C" fn interrupt_macro_task(_arg: *mut c_void) {
    let ticks = xTaskGetTickCount();
    let hits = tick_hits();
    raise_interrupt(1);
    record(0, xTaskGetTickCount().wrapping_sub(ticks));
    record(1, tick_hits().wrapping_sub(hits));

    taskDISABLE_INTERRUPTS();
    let ticks = xTaskGetTickCount();
    let hits = tick_hits();
    raise_interrupt(3);
    record(2, xTaskGetTickCount().wrapping_sub(ticks));
    record(3, tick_hits().wrapping_sub(hits));

    taskENABLE_INTERRUPTS();
    record(4, u32::from(xTaskGetTickCount() != ticks));
    let ticks = xTaskGetTickCount();
    let hits = tick_hits();
    raise_interrupt(1);
    record(5, xTaskGetTickCount().wrapping_sub(ticks));
    record(6, tick_hits().wrapping_sub(hits));

    // The mask does not nest: one enable ends two disables.
    taskDISABLE_INTERRUPTS();
    taskDISABLE_INTERRUPTS();
    taskENABLE_INTERRUPTS();
    let ticks = xTaskGetTickCount();
    raise_interrupt(1);
    record(7, xTaskGetTickCount().wrapping_sub(ticks));
    vTaskEndScheduler();
}

/// STD-KRN-002: Interrupt enable macros
/// @relation(SRS-KRN-002)
#[test]
fn std_krn_002_interrupt_enable_macros() {
    let _guard = test_lock();
    clear_records();
    spawn(interrupt_macro_task, c"mask", 1);
    vTaskStartScheduler();
    // The interrupt is served before the disable.
    assert_eq!(recorded(0), 1);
    assert_eq!(recorded(1), 1);
    // taskDISABLE_INTERRUPTS stops the toggle for the whole disabled interval.
    assert_eq!(recorded(2), 0);
    assert_eq!(recorded(3), 0);
    // taskENABLE_INTERRUPTS resumes it.
    assert_eq!(recorded(4), 1);
    assert_eq!(recorded(5), 1);
    assert_eq!(recorded(6), 1);
    assert_eq!(recorded(7), 1);
}
