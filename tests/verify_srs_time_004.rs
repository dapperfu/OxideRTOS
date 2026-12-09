//! Host verification for SRS-TIME-004, written from the requirement text and STD-TIME-004.
//!
//! @relation(SRS-TIME-004)
//!
//! SRS-TIME-004: When configUSE_TIME_SLICING equals 0, the OxideRTOS CSCI shall leave an equal-priority
//! task running until it blocks, yields, or is preempted by a higher-priority task, as the FreeRTOS
//! Kernel V11.3.3 reference describes.
//!
//! The alternate image of STD-TIME-004 is the host time-slicing control set off.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static LOG: [AtomicU32; 64] = [const { AtomicU32::new(0) }; 64];
static LEN: AtomicU32 = AtomicU32::new(0);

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

extern "C" fn keeps_running(_arg: *mut c_void) {
    for _ in 0..3 {
        note(1);
        xPortSysTickHandler();
    }
    note(1);
    vTaskEndScheduler();
}

extern "C" fn other(_arg: *mut c_void) {
    note(2);
    vTaskEndScheduler();
}

#[test]
fn ticks_do_not_rotate_equal_tasks() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    set_time_slicing(false);
    spawn(keeps_running, c"first", 2);
    spawn(other, c"second", 2);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 1, 1, 1]);
}

extern "C" fn ticks_then_yields(_arg: *mut c_void) {
    for _ in 0..3 {
        xPortSysTickHandler();
    }
    note(1);
    taskYIELD();
    note(3);
    vTaskEndScheduler();
}

extern "C" fn peer_notes(_arg: *mut c_void) {
    note(2);
}

#[test]
fn a_yield_hands_over_to_the_equal_task() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    set_time_slicing(false);
    spawn(ticks_then_yields, c"first", 2);
    spawn(peer_notes, c"second", 2);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2, 3]);
}

extern "C" fn ticks_then_blocks(_arg: *mut c_void) {
    for _ in 0..3 {
        xPortSysTickHandler();
    }
    note(1);
    vTaskDelay(2);
    note(3);
    vTaskEndScheduler();
}

#[test]
fn blocking_hands_over_to_the_equal_task() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    set_time_slicing(false);
    spawn(ticks_then_blocks, c"first", 2);
    spawn(peer_notes, c"second", 2);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2, 3]);
}

extern "C" fn high_wakes(_arg: *mut c_void) {
    vTaskDelay(2);
    note(5);
}

extern "C" fn preempted_then_continues(_arg: *mut c_void) {
    for _ in 0..4 {
        note(1);
        xPortSysTickHandler();
    }
    vTaskEndScheduler();
}

#[test]
fn a_higher_task_preempts_and_then_the_same_equal_task_continues() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    set_time_slicing(false);
    spawn(high_wakes, c"high", 3);
    spawn(preempted_then_continues, c"first", 2);
    spawn(other, c"second", 2);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 1, 5, 1, 1]);
}
