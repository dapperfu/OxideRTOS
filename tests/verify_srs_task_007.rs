//! Host verification for SRS-TASK-007, written from the requirement text and STD-TASK-007.
//!
//! @relation(SRS-TASK-007)
//!
//! SRS-TASK-007: The OxideRTOS CSCI shall make the task named by vTaskSuspend ineligible to run until
//! vTaskResume or xTaskResumeFromISR resumes it, treating a null handle as the calling task.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static LOG: [AtomicU32; 32] = [const { AtomicU32::new(0) }; 32];
static LEN: AtomicU32 = AtomicU32::new(0);
static OTHER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static STATE: AtomicU32 = AtomicU32::new(u32::MAX);
static RUNS: AtomicU32 = AtomicU32::new(0);
static WOKEN: AtomicI32 = AtomicI32::new(-9);
static RESULT: AtomicI32 = AtomicI32::new(-9);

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
    STATE.store(u32::MAX, SeqCst);
    RUNS.store(0, SeqCst);
    WOKEN.store(-9, SeqCst);
    RESULT.store(-9, SeqCst);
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

/// A low-priority task that would run on every tick it is eligible for.
extern "C" fn low_counter(_arg: *mut c_void) {
    loop {
        RUNS.fetch_add(1, SeqCst);
        vTaskDelay(1);
    }
}

extern "C" fn suspend_then_resume(_arg: *mut c_void) {
    let low = OTHER.load(SeqCst);
    vTaskDelay(2);
    vTaskSuspend(low);
    STATE.store(eTaskGetState(low) as u32, SeqCst);
    let at_suspend = RUNS.load(SeqCst);
    // Longer than a 10-tick delay, per STD-TASK-007.
    vTaskDelay(15);
    note(at_suspend);
    note(RUNS.load(SeqCst));
    vTaskResume(low);
    vTaskDelay(3);
    note(RUNS.load(SeqCst));
    vTaskEndScheduler();
}

#[test]
fn suspended_task_does_not_run_until_vtaskresume() {
    let _guard = test_lock();
    clear();
    let low = spawn(low_counter, c"low", 1);
    OTHER.store(low, SeqCst);
    spawn(suspend_then_resume, c"ctl", 2);
    vTaskStartScheduler();
    assert_eq!(STATE.load(SeqCst), eTaskState::eSuspended as u32);
    let seen = notes();
    assert_eq!(seen.len(), 3);
    assert!(seen[0] >= 1);
    assert_eq!(seen[1], seen[0], "suspended task ran");
    assert!(seen[2] > seen[1], "resumed task did not run");
}

extern "C" fn delayed_then_suspended(_arg: *mut c_void) {
    vTaskDelay(3);
    note(2);
}

extern "C" fn suspend_blocked(_arg: *mut c_void) {
    let other = OTHER.load(SeqCst);
    vTaskSuspend(other);
    // The 3-tick delay of the suspended task expires inside this delay. Suspend is not a timeout.
    vTaskDelay(10);
    STATE.store(eTaskGetState(other) as u32, SeqCst);
    note(1);
    vTaskResume(other);
    vTaskDelay(2);
    vTaskEndScheduler();
}

#[test]
fn suspending_a_delayed_task_outlasts_its_delay() {
    let _guard = test_lock();
    clear();
    let other = spawn(delayed_then_suspended, c"delayed", 2);
    OTHER.store(other, SeqCst);
    spawn(suspend_blocked, c"ctl", 1);
    vTaskStartScheduler();
    assert_eq!(STATE.load(SeqCst), eTaskState::eSuspended as u32);
    assert_eq!(notes(), vec![1, 2]);
}

extern "C" fn high_suspends_self(_arg: *mut c_void) {
    note(1);
    vTaskSuspend(core::ptr::null_mut());
    note(4);
    vTaskEndScheduler();
}

extern "C" fn isr_resumer(_arg: *mut c_void) {
    let high = OTHER.load(SeqCst);
    STATE.store(eTaskGetState(high) as u32, SeqCst);
    note(2);
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    RESULT.store(xTaskResumeFromISR(high, &mut woken), SeqCst);
    WOKEN.store(woken, SeqCst);
    note(3);
    vPortSimulateInterruptExit();
    note(5);
    vTaskEndScheduler();
}

#[test]
fn null_handle_suspends_the_caller_and_isr_resume_sets_the_woken_flag() {
    let _guard = test_lock();
    clear();
    let high = spawn(high_suspends_self, c"high", 3);
    OTHER.store(high, SeqCst);
    spawn(isr_resumer, c"isr", 1);
    vTaskStartScheduler();
    assert_eq!(STATE.load(SeqCst), eTaskState::eSuspended as u32);
    assert_eq!(WOKEN.load(SeqCst), pdTRUE);
    assert_eq!(RESULT.load(SeqCst), pdTRUE);
    // The resumed task runs after the interrupt returns, before the interrupted task continues.
    assert_eq!(notes(), vec![1, 2, 3, 4]);
}

extern "C" fn low_suspends_self(_arg: *mut c_void) {
    note(1);
    vTaskSuspend(core::ptr::null_mut());
    note(5);
    vTaskEndScheduler();
}

extern "C" fn isr_resumer_of_lower(_arg: *mut c_void) {
    vTaskDelay(1);
    let low = OTHER.load(SeqCst);
    note(2);
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    RESULT.store(xTaskResumeFromISR(low, &mut woken), SeqCst);
    WOKEN.store(woken, SeqCst);
    vPortSimulateInterruptExit();
    note(3);
    STATE.store(eTaskGetState(low) as u32, SeqCst);
    vTaskDelay(1);
    note(9);
}

#[test]
fn isr_resume_of_a_lower_priority_task_does_not_set_the_woken_flag() {
    let _guard = test_lock();
    clear();
    let low = spawn(low_suspends_self, c"low", 1);
    OTHER.store(low, SeqCst);
    spawn(isr_resumer_of_lower, c"isr", 2);
    vTaskStartScheduler();
    assert_eq!(WOKEN.load(SeqCst), pdFALSE);
    assert_eq!(RESULT.load(SeqCst), pdFALSE);
    assert_eq!(STATE.load(SeqCst), eTaskState::eReady as u32);
    assert_eq!(notes(), vec![1, 2, 3, 5]);
}

extern "C" fn resume_not_suspended(_arg: *mut c_void) {
    let other = OTHER.load(SeqCst);
    // The other task is blocked in a delay, not suspended: vTaskResume must leave it blocked.
    vTaskResume(other);
    STATE.store(eTaskGetState(other) as u32, SeqCst);
    note(1);
    vTaskDelay(10);
    vTaskEndScheduler();
}

extern "C" fn long_delay(_arg: *mut c_void) {
    vTaskDelay(5);
    note(2);
}

#[test]
fn resume_of_a_task_that_is_not_suspended_has_no_effect() {
    let _guard = test_lock();
    clear();
    let other = spawn(long_delay, c"delay", 3);
    OTHER.store(other, SeqCst);
    spawn(resume_not_suspended, c"ctl", 2);
    vTaskStartScheduler();
    assert_eq!(STATE.load(SeqCst), eTaskState::eBlocked as u32);
    assert_eq!(notes(), vec![1, 2]);
}
