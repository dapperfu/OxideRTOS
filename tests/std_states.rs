//! Host development checks for the state requirements.
//!
//! These checks are written from the Software Test Description cases in `reqs/std/states.sdoc`.
//! They run on the hosted x86-64 development build. They do not replace the bench procedure of
//! those cases and they are not qualification evidence. Where a case names GPIO pins and a logic
//! analyzer, these checks record order and tick counts in atomics instead.

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use oxide_rtos::{
    taskSCHEDULER_NOT_STARTED, taskSCHEDULER_RUNNING, taskSCHEDULER_SUSPENDED, test_lock, vPortSimulateInterruptEnter,
    vPortSimulateInterruptExit, vTaskEndScheduler, vTaskStartScheduler, vTaskSuspendAll, xTaskCreateStatic,
    xTaskGetSchedulerState, xTaskResumeAll, StackType_t, StaticTask_t,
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
