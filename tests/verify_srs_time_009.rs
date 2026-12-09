//! Host verification for SRS-TIME-009, written from the requirement text and STD-TIME-009.
//!
//! @relation(SRS-TIME-009)
//!
//! SRS-TIME-009: The OxideRTOS CSCI shall not block a task because of a lower-priority task except for a
//! bounded kernel critical section or for a blocking service that the affected task itself calls.
//!
//! This host check covers the test part of STD-TIME-009. The bound on kernel critical sections is
//! qualified by analysis and by STD-TIME-006, not here.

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

extern "C" fn high_spins(_arg: *mut c_void) {
    for _ in 0..10 {
        note(1);
        xPortSysTickHandler();
    }
    note(1);
    vTaskEndScheduler();
}

extern "C" fn low(_arg: *mut c_void) {
    loop {
        note(2);
        xPortSysTickHandler();
    }
}

#[test]
fn a_ready_high_task_is_never_held_by_a_ready_low_task() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    spawn(high_spins, c"high", 2);
    spawn(low, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1; 11]);
}

extern "C" fn high_wakes(_arg: *mut c_void) {
    for _ in 0..3 {
        vTaskDelay(2);
        note(1);
    }
    vTaskEndScheduler();
}

#[test]
fn a_high_task_waking_from_its_own_delay_runs_at_once_over_a_busy_low_task() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    spawn(high_wakes, c"high", 2);
    spawn(low, c"low", 1);
    vTaskStartScheduler();
    // Each wake takes the processor on the tick it is due: two low turns per 2-tick delay.
    assert_eq!(notes(), vec![2, 2, 1, 2, 2, 1, 2, 2, 1]);
}
