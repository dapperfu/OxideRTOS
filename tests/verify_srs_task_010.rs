//! Host verification for SRS-TASK-010, written from the requirement text and STD-TASK-010.
//!
//! @relation(SRS-TASK-010)
//!
//! SRS-TASK-010: The OxideRTOS CSCI shall return from eTaskGetState one of eRunning, eReady, eBlocked,
//! eSuspended, or eDeleted, using those values for the conditions the FreeRTOS Kernel V11.3.3 reference
//! assigns to them.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static RUNNING: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static READY: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static DELAYED: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static SUSPENDED: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static DELETED: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static WAITING: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static QUEUE: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static STATES: [AtomicU32; 6] = [const { AtomicU32::new(u32::MAX) }; 6];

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

extern "C" fn delayed(_arg: *mut c_void) {
    vTaskDelay(100);
}

extern "C" fn suspended(_arg: *mut c_void) {
    vTaskSuspend(core::ptr::null_mut());
}

extern "C" fn waiting(_arg: *mut c_void) {
    let mut item = 0u32;
    let _ = xQueueReceive(QUEUE.load(SeqCst), (&raw mut item).cast(), portMAX_DELAY);
}

extern "C" fn ready_ticker(_arg: *mut c_void) {
    // Ticks wake the observer, which preempts this task and leaves it ready.
    for _ in 0..20 {
        xPortSysTickHandler();
    }
}

extern "C" fn never_runs(_arg: *mut c_void) {}

extern "C" fn observer(_arg: *mut c_void) {
    vTaskDelay(1);
    STATES[0].store(eTaskGetState(RUNNING.load(SeqCst)) as u32, SeqCst);
    STATES[1].store(eTaskGetState(READY.load(SeqCst)) as u32, SeqCst);
    STATES[2].store(eTaskGetState(DELAYED.load(SeqCst)) as u32, SeqCst);
    STATES[3].store(eTaskGetState(SUSPENDED.load(SeqCst)) as u32, SeqCst);
    vTaskDelete(DELETED.load(SeqCst));
    STATES[4].store(eTaskGetState(DELETED.load(SeqCst)) as u32, SeqCst);
    STATES[5].store(eTaskGetState(WAITING.load(SeqCst)) as u32, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn each_condition_reports_its_reference_state() {
    let _guard = test_lock();
    for slot in &STATES {
        slot.store(u32::MAX, SeqCst);
    }
    QUEUE.store(xQueueCreate(1, 4), SeqCst);
    RUNNING.store(spawn(observer, c"running", 4), SeqCst);
    DELAYED.store(spawn(delayed, c"delayed", 3), SeqCst);
    SUSPENDED.store(spawn(suspended, c"suspended", 3), SeqCst);
    WAITING.store(spawn(waiting, c"waiting", 3), SeqCst);
    READY.store(spawn(ready_ticker, c"ready", 1), SeqCst);
    DELETED.store(spawn(never_runs, c"deleted", 1), SeqCst);
    vTaskStartScheduler();
    assert_eq!(STATES[0].load(SeqCst), eTaskState::eRunning as u32);
    assert_eq!(STATES[1].load(SeqCst), eTaskState::eReady as u32);
    assert_eq!(STATES[2].load(SeqCst), eTaskState::eBlocked as u32);
    assert_eq!(STATES[3].load(SeqCst), eTaskState::eSuspended as u32);
    assert_eq!(STATES[4].load(SeqCst), eTaskState::eDeleted as u32);
    // An indefinite wait on an object is blocked, not suspended.
    assert_eq!(STATES[5].load(SeqCst), eTaskState::eBlocked as u32);
}

#[test]
fn a_created_task_is_ready_before_the_scheduler_starts() {
    let _guard = test_lock();
    let task = spawn(never_runs, c"fresh", 1);
    assert_eq!(eTaskGetState(task), eTaskState::eReady);
}
