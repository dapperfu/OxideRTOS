//! Host verification for SRS-TIME-003, written from the requirement text and STD-TIME-003.
//!
//! @relation(SRS-TIME-003)
//!
//! SRS-TIME-003: When configUSE_PREEMPTION equals 1 and configUSE_TIME_SLICING equals 1, the OxideRTOS
//! CSCI shall rotate equal-priority ready tasks at each tick.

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

extern "C" fn slicer(arg: *mut c_void) {
    let id = arg as usize as u32;
    loop {
        if LEN.load(SeqCst) >= 6 {
            vTaskEndScheduler();
        }
        note(id);
        // One tick edge per turn; the tick hands the processor to the other task.
        xPortSysTickHandler();
    }
}

#[test]
fn two_equal_tasks_alternate_at_each_tick() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    assert_eq!(configUSE_PREEMPTION, 1);
    assert_eq!(configUSE_TIME_SLICING, 1);
    for id in [1usize, 2] {
        assert_eq!(
            xTaskCreate(
                Some(slicer),
                c"slice".as_ptr(),
                1024,
                id as *mut c_void,
                2,
                core::ptr::null_mut()
            ),
            pdPASS
        );
    }
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2, 1, 2, 1, 2]);
}

#[test]
fn three_equal_tasks_rotate_in_turn() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    for id in [1usize, 2, 3] {
        assert_eq!(
            xTaskCreate(
                Some(slicer),
                c"slice".as_ptr(),
                1024,
                id as *mut c_void,
                2,
                core::ptr::null_mut()
            ),
            pdPASS
        );
    }
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2, 3, 1, 2, 3]);
}

extern "C" fn lone_high(_arg: *mut c_void) {
    for _ in 0..4 {
        note(1);
        xPortSysTickHandler();
    }
    vTaskEndScheduler();
}

extern "C" fn lower(_arg: *mut c_void) {
    note(9);
}

#[test]
fn a_tick_does_not_rotate_to_a_lower_priority_task() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    spawn(lone_high, c"high", 2);
    spawn(lower, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 1, 1, 1]);
}
