//! Host development checks for the state requirements.
//!
//! These checks are written from the Software Test Description cases in `reqs/std/states.sdoc`.
//! They run on the hosted x86-64 development build. They do not replace the bench procedure of
//! those cases and they are not qualification evidence. Where a case names GPIO pins and a logic
//! analyzer, these checks record order and tick counts in atomics instead.

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use oxide_rtos::{
    omit_idle_task_memory, taskSCHEDULER_NOT_STARTED, taskSCHEDULER_RUNNING, taskSCHEDULER_SUSPENDED, test_lock,
    vPortSimulateInterruptEnter, vPortSimulateInterruptExit, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler,
    vTaskSuspendAll, xTaskCreateStatic, xTaskGetSchedulerState, xTaskGetTickCount, xTaskResumeAll, StackType_t,
    StaticTask_t,
};

const STACK_WORDS: u32 = 2048;
const UNSET: i32 = -1;

static STATE_IN_TASK: AtomicI32 = AtomicI32::new(UNSET);
static STATE_SUSPENDED: AtomicI32 = AtomicI32::new(UNSET);
static STATE_RESUMED: AtomicI32 = AtomicI32::new(UNSET);
static IRQ_FLAG: AtomicBool = AtomicBool::new(false);
static IRQ_FLAG_BEFORE: AtomicBool = AtomicBool::new(true);

/// Start a task in caller storage, as the cases that name a static task require.
fn spawn_static(entry: extern "C" fn(*mut c_void), label: &core::ffi::CStr, priority: u32) {
    let tcb: &'static mut StaticTask_t = Box::leak(Box::new(StaticTask_t { bytes: [0; 768] }));
    let stack: &'static mut [StackType_t] = Box::leak(vec![0; STACK_WORDS as usize].into_boxed_slice());
    let handle = xTaskCreateStatic(
        Some(entry),
        label.as_ptr(),
        STACK_WORDS,
        core::ptr::null_mut(),
        priority,
        stack.as_mut_ptr(),
        tcb,
    );
    assert!(!handle.is_null());
}

/// Stand-in for the GPIO interrupt of the bench. The handler runs in the simulated interrupt.
fn gpio_interrupt(handler: fn()) {
    vPortSimulateInterruptEnter();
    handler();
    vPortSimulateInterruptExit();
}

fn set_irq_flag() {
    IRQ_FLAG.store(true, Ordering::SeqCst);
}

extern "C" fn four_states_task(_arg: *mut c_void) {
    STATE_IN_TASK.store(xTaskGetSchedulerState(), Ordering::SeqCst);
    vTaskSuspendAll();
    STATE_SUSPENDED.store(xTaskGetSchedulerState(), Ordering::SeqCst);
    xTaskResumeAll();
    STATE_RESUMED.store(xTaskGetSchedulerState(), Ordering::SeqCst);
    IRQ_FLAG_BEFORE.store(IRQ_FLAG.load(Ordering::SeqCst), Ordering::SeqCst);
    gpio_interrupt(set_irq_flag);
    vTaskEndScheduler();
}

/// STD-STATE-001: Four operating states
/// @relation(SRS-STATE-001)
#[test]
fn std_state_001_four_operating_states() {
    let _guard = test_lock();
    STATE_IN_TASK.store(UNSET, Ordering::SeqCst);
    STATE_SUSPENDED.store(UNSET, Ordering::SeqCst);
    STATE_RESUMED.store(UNSET, Ordering::SeqCst);
    IRQ_FLAG.store(false, Ordering::SeqCst);
    IRQ_FLAG_BEFORE.store(true, Ordering::SeqCst);

    let before_start = xTaskGetSchedulerState();
    spawn_static(four_states_task, c"states", 1);
    vTaskStartScheduler();

    let in_task = STATE_IN_TASK.load(Ordering::SeqCst);
    let suspended = STATE_SUSPENDED.load(Ordering::SeqCst);
    assert_eq!(before_start, taskSCHEDULER_NOT_STARTED);
    assert_eq!(in_task, taskSCHEDULER_RUNNING);
    assert_eq!(suspended, taskSCHEDULER_SUSPENDED);
    assert_ne!(before_start, in_task);
    assert_ne!(in_task, suspended);
    assert_ne!(before_start, suspended);
    assert_eq!(STATE_RESUMED.load(Ordering::SeqCst), taskSCHEDULER_RUNNING);
    assert!(!IRQ_FLAG_BEFORE.load(Ordering::SeqCst));
    assert!(IRQ_FLAG.load(Ordering::SeqCst));
}

static TASK_PIN: AtomicBool = AtomicBool::new(false);
static START_RETURNED: AtomicBool = AtomicBool::new(false);
static RETURNED_AT_CHECK: AtomicBool = AtomicBool::new(true);
static TICKS_AT_CHECK: AtomicU32 = AtomicU32::new(0);

/// Asserts the task pin, then checks after 100 ticks whether the start call has returned.
/// The host check ends the scheduler afterwards so the test process can finish.
extern "C" fn start_task(_arg: *mut c_void) {
    TASK_PIN.store(true, Ordering::SeqCst);
    let begin = xTaskGetTickCount();
    vTaskDelay(100);
    TICKS_AT_CHECK.store(xTaskGetTickCount().wrapping_sub(begin), Ordering::SeqCst);
    RETURNED_AT_CHECK.store(START_RETURNED.load(Ordering::SeqCst), Ordering::SeqCst);
    vTaskEndScheduler();
}

fn reset_start_records() {
    TASK_PIN.store(false, Ordering::SeqCst);
    START_RETURNED.store(false, Ordering::SeqCst);
    RETURNED_AT_CHECK.store(true, Ordering::SeqCst);
    TICKS_AT_CHECK.store(0, Ordering::SeqCst);
}

/// STD-STATE-002: Scheduler start
/// @relation(SRS-STATE-002)
#[test]
fn std_state_002_start_enters_task_context_without_returning() {
    let _guard = test_lock();
    reset_start_records();
    spawn_static(start_task, c"start", 1);
    assert_eq!(xTaskGetSchedulerState(), taskSCHEDULER_NOT_STARTED);
    assert!(!TASK_PIN.load(Ordering::SeqCst));

    vTaskStartScheduler();
    START_RETURNED.store(true, Ordering::SeqCst);

    assert!(TASK_PIN.load(Ordering::SeqCst));
    assert!(TICKS_AT_CHECK.load(Ordering::SeqCst) >= 100);
    assert!(!RETURNED_AT_CHECK.load(Ordering::SeqCst));
}

/// STD-STATE-002: Scheduler start
/// @relation(SRS-STATE-002)
#[test]
fn std_state_002_start_returns_when_idle_memory_is_missing() {
    let _guard = test_lock();
    reset_start_records();
    omit_idle_task_memory(true);
    spawn_static(start_task, c"start", 1);

    vTaskStartScheduler();
    START_RETURNED.store(true, Ordering::SeqCst);

    assert!(START_RETURNED.load(Ordering::SeqCst));
    assert!(!TASK_PIN.load(Ordering::SeqCst));
    assert_eq!(xTaskGetSchedulerState(), taskSCHEDULER_NOT_STARTED);
}
