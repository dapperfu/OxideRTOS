//! Host development checks for the state requirements.
//!
//! These checks are written from the Software Test Description cases in `reqs/std/states.sdoc`.
//! They run on the hosted x86-64 development build. They do not replace the bench procedure of
//! those cases and they are not qualification evidence. Where a case names GPIO pins and a logic
//! analyzer, these checks record order and tick counts in atomics instead.

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    errQUEUE_EMPTY, omit_idle_task_memory, taskSCHEDULER_NOT_STARTED, taskSCHEDULER_RUNNING, taskSCHEDULER_SUSPENDED,
    test_lock, vPortSimulateInterruptEnter, vPortSimulateInterruptExit, vTaskDelay, vTaskEndScheduler,
    vTaskStartScheduler, vTaskSuspendAll, xQueueCreate, xQueueReceive, xTaskCreateStatic, xTaskGetSchedulerState,
    xTaskGetTickCount, xTaskResumeAll, QueueHandle_t, StackType_t, StaticTask_t, ASSERT_HITS,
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

static QUEUE: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static CODE: AtomicI32 = AtomicI32::new(UNSET);
static ELAPSED: AtomicU32 = AtomicU32::new(u32::MAX);
static ASSERTS: AtomicU32 = AtomicU32::new(u32::MAX);
static REACHED_END: AtomicBool = AtomicBool::new(false);

fn reset_blocking_records() {
    CODE.store(UNSET, Ordering::SeqCst);
    ELAPSED.store(u32::MAX, Ordering::SeqCst);
    ASSERTS.store(u32::MAX, Ordering::SeqCst);
    REACHED_END.store(false, Ordering::SeqCst);
}

/// An empty queue of one 4-byte item, stored for the task under check.
fn make_empty_queue() -> QueueHandle_t {
    let queue = xQueueCreate(1, 4);
    assert!(!queue.is_null());
    QUEUE.store(queue, Ordering::SeqCst);
    queue
}

fn receive_from_empty_queue(ticks: u32) -> i32 {
    let mut item = 0u32;
    let queue = QUEUE.load(Ordering::SeqCst) as QueueHandle_t;
    xQueueReceive(queue, (&raw mut item).cast(), ticks)
}

extern "C" fn receive_five_task(_arg: *mut c_void) {
    let begin = xTaskGetTickCount();
    let code = receive_from_empty_queue(5);
    ELAPSED.store(xTaskGetTickCount().wrapping_sub(begin), Ordering::SeqCst);
    CODE.store(code, Ordering::SeqCst);
    REACHED_END.store(true, Ordering::SeqCst);
    vTaskEndScheduler();
}

fn delay_five_ticks() {
    vTaskDelay(5);
}

extern "C" fn delay_in_interrupt_task(_arg: *mut c_void) {
    let asserts = ASSERT_HITS.load(Ordering::SeqCst);
    let begin = xTaskGetTickCount();
    gpio_interrupt(delay_five_ticks);
    ELAPSED.store(xTaskGetTickCount().wrapping_sub(begin), Ordering::SeqCst);
    ASSERTS.store(
        ASSERT_HITS.load(Ordering::SeqCst).wrapping_sub(asserts),
        Ordering::SeqCst,
    );
    REACHED_END.store(true, Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn block_while_suspended_task(_arg: *mut c_void) {
    let asserts = ASSERT_HITS.load(Ordering::SeqCst);
    vTaskSuspendAll();
    vTaskDelay(5);
    let code = receive_from_empty_queue(5);
    ASSERTS.store(
        ASSERT_HITS.load(Ordering::SeqCst).wrapping_sub(asserts),
        Ordering::SeqCst,
    );
    xTaskResumeAll();
    CODE.store(code, Ordering::SeqCst);
    REACHED_END.store(true, Ordering::SeqCst);
    vTaskEndScheduler();
}

/// STD-STATE-003: Blocking only in task context
/// @relation(SRS-STATE-003)
#[test]
fn std_state_003_task_blocks_for_the_timeout() {
    let _guard = test_lock();
    reset_blocking_records();
    make_empty_queue();
    spawn_static(receive_five_task, c"recv5", 1);
    vTaskStartScheduler();
    assert!(REACHED_END.load(Ordering::SeqCst));
    assert_eq!(CODE.load(Ordering::SeqCst), errQUEUE_EMPTY);
    assert_eq!(ELAPSED.load(Ordering::SeqCst), 5);
}

/// STD-STATE-003: Blocking only in task context
/// @relation(SRS-STATE-003)
#[test]
fn std_state_003_delay_in_interrupt_asserts_without_blocking() {
    let _guard = test_lock();
    reset_blocking_records();
    spawn_static(delay_in_interrupt_task, c"irqdelay", 1);
    vTaskStartScheduler();
    assert!(REACHED_END.load(Ordering::SeqCst));
    assert_eq!(ASSERTS.load(Ordering::SeqCst), 1);
    assert_eq!(ELAPSED.load(Ordering::SeqCst), 0);
}

/// STD-STATE-003: Blocking only in task context
/// @relation(SRS-STATE-003)
#[test]
fn std_state_003_blocking_call_while_suspended_asserts_without_blocking() {
    let _guard = test_lock();
    reset_blocking_records();
    make_empty_queue();
    spawn_static(block_while_suspended_task, c"susblock", 1);
    vTaskStartScheduler();
    assert!(REACHED_END.load(Ordering::SeqCst));
    assert_eq!(ASSERTS.load(Ordering::SeqCst), 2);
    assert_eq!(CODE.load(Ordering::SeqCst), errQUEUE_EMPTY);
}

/// STD-STATE-003: Blocking only in task context
/// @relation(SRS-STATE-003)
#[test]
fn std_state_003_blocking_call_before_start_does_not_block() {
    let _guard = test_lock();
    make_empty_queue();
    vTaskDelay(5);
    assert_eq!(receive_from_empty_queue(5), errQUEUE_EMPTY);
    assert_eq!(xTaskGetSchedulerState(), taskSCHEDULER_NOT_STARTED);
    assert_eq!(xTaskGetTickCount(), 0);
}
