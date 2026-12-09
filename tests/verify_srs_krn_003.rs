//! Host verification for SRS-KRN-003, written from the requirement text and STD-KRN-003.
//!
//! @relation(SRS-KRN-003)
//!
//! SRS-KRN-003: The OxideRTOS CSCI shall suspend scheduling on vTaskSuspendAll without masking interrupts
//! and resume scheduling on xTaskResumeAll, performing a pending context switch when a higher-priority
//! task is ready.
//!
//! STD-KRN-003 shows that interrupts stay unmasked through the tick pin, which is the tick hook
//! (LLR-KRN-006-03 rationale): the tick hook keeps running during the suspension.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicI32, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static RESUME: AtomicI32 = AtomicI32::new(-9);
static HOOKS: AtomicU32 = AtomicU32::new(u32::MAX);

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

extern "C" fn high(_arg: *mut c_void) {
    vTaskDelay(1);
    note(100);
    vTaskEndScheduler();
}

extern "C" fn low_suspends(_arg: *mut c_void) {
    vTaskSuspendAll();
    // The higher task's delay ends inside these ticks.
    for _ in 0..3 {
        xPortSysTickHandler();
    }
    note(1);
    RESUME.store(xTaskResumeAll(), SeqCst);
    note(9);
}

#[test]
fn the_pending_switch_happens_at_resume() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    RESUME.store(-9, SeqCst);
    spawn(high, c"high", 3);
    spawn(low_suspends, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 100]);
}

extern "C" fn high_ends_later(_arg: *mut c_void) {
    vTaskDelay(1);
    note(100);
}

extern "C" fn low_records_resume(_arg: *mut c_void) {
    vTaskSuspendAll();
    xPortSysTickHandler();
    RESUME.store(xTaskResumeAll(), SeqCst);
    note(2);
    vTaskSuspendAll();
    let second = xTaskResumeAll();
    note(50 + second as u32);
    vTaskEndScheduler();
}

#[test]
fn resume_reports_whether_it_switched() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    RESUME.store(-9, SeqCst);
    spawn(high_ends_later, c"high", 3);
    spawn(low_records_resume, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(RESUME.load(SeqCst), pdTRUE);
    assert_eq!(notes(), vec![100, 2, 50 + pdFALSE as u32]);
}

extern "C" fn ticker(_arg: *mut c_void) {
    let before = TICK_HITS.load(SeqCst);
    vTaskSuspendAll();
    for _ in 0..4 {
        xPortSysTickHandler();
    }
    HOOKS.store(TICK_HITS.load(SeqCst) - before, SeqCst);
    let _ = xTaskResumeAll();
    vTaskEndScheduler();
}

#[test]
fn the_tick_pin_continues_while_scheduling_is_suspended() {
    let _guard = test_lock();
    HOOKS.store(u32::MAX, SeqCst);
    spawn(ticker, c"tick", 1);
    vTaskStartScheduler();
    assert_eq!(HOOKS.load(SeqCst), 4);
}

extern "C" fn isr_in_suspend(_arg: *mut c_void) {
    vTaskSuspendAll();
    // Interrupt-context services still run during the suspension.
    vPortSimulateInterruptEnter();
    note(xTaskGetSchedulerState() as u32);
    vPortSimulateInterruptExit();
    let _ = xTaskResumeAll();
    note(xTaskGetSchedulerState() as u32);
    vTaskEndScheduler();
}

#[test]
fn suspension_is_reported_and_ends_on_resume() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    spawn(isr_in_suspend, c"isr", 1);
    vTaskStartScheduler();
    assert_eq!(
        notes(),
        vec![taskSCHEDULER_SUSPENDED as u32, taskSCHEDULER_RUNNING as u32]
    );
}
