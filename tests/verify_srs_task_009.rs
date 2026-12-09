//! Host verification for SRS-TASK-009, written from the requirement text and STD-TASK-009.
//!
//! @relation(SRS-TASK-009)
//!
//! SRS-TASK-009: The OxideRTOS CSCI shall, when taskYIELD is called, switch to another ready task of
//! equal priority when one exists and otherwise continue the calling task.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static LOG: [AtomicU32; 32] = [const { AtomicU32::new(0) }; 32];
static LEN: AtomicU32 = AtomicU32::new(0);
static TICK_A: AtomicU32 = AtomicU32::new(0);
static TICK_B: AtomicU32 = AtomicU32::new(0);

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

fn spawn(entry: extern "C" fn(*mut c_void), label: &CStr, priority: u32) {
    assert_eq!(
        xTaskCreate(
            Some(entry),
            label.as_ptr(),
            2048,
            core::ptr::null_mut(),
            priority,
            core::ptr::null_mut()
        ),
        pdPASS
    );
}

extern "C" fn first(_arg: *mut c_void) {
    note(1);
    taskYIELD();
    note(3);
    // The peer is now blocked, so no ready task of equal priority exists.
    TICK_A.store(xTaskGetTickCount(), SeqCst);
    taskYIELD();
    TICK_B.store(xTaskGetTickCount(), SeqCst);
    note(4);
    vTaskEndScheduler();
}

extern "C" fn peer(_arg: *mut c_void) {
    note(2);
    vTaskDelay(portMAX_DELAY);
    note(9);
}

#[test]
fn yield_switches_to_a_ready_equal_task_and_otherwise_continues() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    spawn(first, c"first", 2);
    spawn(peer, c"peer", 2);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2, 3, 4]);
    assert_eq!(TICK_A.load(SeqCst), TICK_B.load(SeqCst));
}

extern "C" fn higher(_arg: *mut c_void) {
    note(1);
    taskYIELD();
    note(2);
    vTaskEndScheduler();
}

extern "C" fn lower(_arg: *mut c_void) {
    note(9);
}

#[test]
fn yield_does_not_switch_to_a_lower_priority_task() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    spawn(higher, c"higher", 3);
    spawn(lower, c"lower", 2);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2]);
}

extern "C" fn rotate(arg: *mut c_void) {
    let id = arg as usize as u32;
    for round in 0..2 {
        note(id * 10 + round);
        taskYIELD();
    }
    if id == 3 {
        vTaskEndScheduler();
    }
}

#[test]
fn yield_among_three_equal_tasks_takes_turns() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    for id in 1..=3usize {
        assert_eq!(
            xTaskCreate(
                Some(rotate),
                c"rot".as_ptr(),
                2048,
                id as *mut c_void,
                2,
                core::ptr::null_mut()
            ),
            pdPASS
        );
    }
    vTaskStartScheduler();
    assert_eq!(notes(), vec![10, 20, 30, 11, 21, 31]);
}
