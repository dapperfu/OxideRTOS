//! Host development checks for the state requirements.
//!
//! These checks are written from the Software Test Description cases in `reqs/std/states.sdoc`.
//! They run on the hosted x86-64 development build. They do not replace the bench procedure of
//! those cases and they are not qualification evidence. Where a case names GPIO pins and a logic
//! analyzer, these checks record order and tick counts in atomics instead.

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    errQUEUE_EMPTY, errQUEUE_FULL, omit_idle_task_memory, pdFALSE, pdPASS, pdTRUE, portMAX_DELAY,
    taskSCHEDULER_NOT_STARTED, taskSCHEDULER_RUNNING, taskSCHEDULER_SUSPENDED, test_lock, ulTaskNotifyTake,
    vPortSimulateInterruptEnter, vPortSimulateInterruptExit, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler,
    vTaskSuspendAll, xPortSysTickHandler, xQueueCreate, xQueueReceive, xQueueSend, xSemaphoreCreateBinary,
    xSemaphoreGive, xSemaphoreGiveFromISR, xSemaphoreTake, xTaskCreateStatic, xTaskGetSchedulerState,
    xTaskGetTickCount, xTaskNotifyWait, xTaskResumeAll, QueueHandle_t, SemaphoreHandle_t, StackType_t, StaticTask_t,
    ASSERT_HITS,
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

static SEM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static SPARE_SEM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static WAITER_PIN: AtomicBool = AtomicBool::new(false);
static WAITER_TAKE: AtomicI32 = AtomicI32::new(UNSET);
static WAITER_PIN_IN_IRQ: AtomicBool = AtomicBool::new(true);
static WAITER_PIN_AFTER_IRQ: AtomicBool = AtomicBool::new(false);
static GIVE_CODE: AtomicI32 = AtomicI32::new(UNSET);
static WOKEN: AtomicI32 = AtomicI32::new(UNSET);
static SPARE_CODE: AtomicI32 = AtomicI32::new(UNSET);
static SPARE_WOKEN: AtomicI32 = AtomicI32::new(UNSET);

fn reset_isr_records() {
    reset_blocking_records();
    WAITER_PIN.store(false, Ordering::SeqCst);
    WAITER_TAKE.store(UNSET, Ordering::SeqCst);
    WAITER_PIN_IN_IRQ.store(true, Ordering::SeqCst);
    WAITER_PIN_AFTER_IRQ.store(false, Ordering::SeqCst);
    GIVE_CODE.store(UNSET, Ordering::SeqCst);
    WOKEN.store(UNSET, Ordering::SeqCst);
    SPARE_CODE.store(UNSET, Ordering::SeqCst);
    SPARE_WOKEN.store(UNSET, Ordering::SeqCst);
}

fn make_binary_semaphore(slot: &AtomicPtr<c_void>) -> SemaphoreHandle_t {
    let sem = xSemaphoreCreateBinary();
    assert!(!sem.is_null());
    slot.store(sem, Ordering::SeqCst);
    sem
}

/// Blocks on the binary semaphore without a timeout and asserts its pin once the take returns.
extern "C" fn waiter_task(_arg: *mut c_void) {
    let code = xSemaphoreTake(SEM.load(Ordering::SeqCst), portMAX_DELAY);
    WAITER_TAKE.store(code, Ordering::SeqCst);
    WAITER_PIN.store(true, Ordering::SeqCst);
}

fn give_from_isr() {
    let mut woken = pdFALSE;
    let code = xSemaphoreGiveFromISR(SEM.load(Ordering::SeqCst), &mut woken);
    GIVE_CODE.store(code, Ordering::SeqCst);
    WOKEN.store(woken, Ordering::SeqCst);
    WAITER_PIN_IN_IRQ.store(WAITER_PIN.load(Ordering::SeqCst), Ordering::SeqCst);
}

fn give_twice_from_isr() {
    give_from_isr();
    let mut woken = pdFALSE;
    let code = xSemaphoreGiveFromISR(SPARE_SEM.load(Ordering::SeqCst), &mut woken);
    SPARE_CODE.store(code, Ordering::SeqCst);
    SPARE_WOKEN.store(woken, Ordering::SeqCst);
}

fn interrupt_and_record(handler: fn()) {
    let asserts = ASSERT_HITS.load(Ordering::SeqCst);
    let begin = xTaskGetTickCount();
    gpio_interrupt(handler);
    WAITER_PIN_AFTER_IRQ.store(WAITER_PIN.load(Ordering::SeqCst), Ordering::SeqCst);
    ELAPSED.store(xTaskGetTickCount().wrapping_sub(begin), Ordering::SeqCst);
    ASSERTS.store(
        ASSERT_HITS.load(Ordering::SeqCst).wrapping_sub(asserts),
        Ordering::SeqCst,
    );
    REACHED_END.store(true, Ordering::SeqCst);
}

/// Interrupted task of lower priority than the waiter.
extern "C" fn interrupted_low_task(_arg: *mut c_void) {
    interrupt_and_record(give_from_isr);
    vTaskEndScheduler();
}

extern "C" fn interrupted_low_two_gives_task(_arg: *mut c_void) {
    interrupt_and_record(give_twice_from_isr);
    vTaskEndScheduler();
}

/// Interrupted task of higher priority than the waiter. It first lets the waiter block.
extern "C" fn interrupted_high_task(_arg: *mut c_void) {
    vTaskDelay(1);
    interrupt_and_record(give_from_isr);
    vTaskEndScheduler();
}

/// Calls the FromISR give from Task Context, outside any interrupt.
extern "C" fn give_from_isr_in_task_context(_arg: *mut c_void) {
    let asserts = ASSERT_HITS.load(Ordering::SeqCst);
    give_from_isr();
    ASSERTS.store(
        ASSERT_HITS.load(Ordering::SeqCst).wrapping_sub(asserts),
        Ordering::SeqCst,
    );
    CODE.store(xSemaphoreTake(SEM.load(Ordering::SeqCst), 0), Ordering::SeqCst);
    REACHED_END.store(true, Ordering::SeqCst);
    vTaskEndScheduler();
}

/// STD-STATE-004: FromISR services
/// @relation(SRS-STATE-004)
///
/// Steps 1 and 2 of the case. Step 3 of the case, the non-FromISR give from the interrupt, has no
/// host check here because the text of SRS-STATE-004 does not state that behavior.
#[test]
fn std_state_004_give_from_isr_readies_the_higher_priority_task() {
    let _guard = test_lock();
    reset_isr_records();
    make_binary_semaphore(&SEM);
    spawn_static(waiter_task, c"high", 2);
    spawn_static(interrupted_low_task, c"low", 1);
    vTaskStartScheduler();
    assert!(REACHED_END.load(Ordering::SeqCst));
    assert_eq!(GIVE_CODE.load(Ordering::SeqCst), pdPASS);
    assert_eq!(WOKEN.load(Ordering::SeqCst), pdTRUE);
    assert!(!WAITER_PIN_IN_IRQ.load(Ordering::SeqCst));
    assert!(WAITER_PIN_AFTER_IRQ.load(Ordering::SeqCst));
    assert_eq!(WAITER_TAKE.load(Ordering::SeqCst), pdPASS);
    assert_eq!(ELAPSED.load(Ordering::SeqCst), 0);
    assert_eq!(ASSERTS.load(Ordering::SeqCst), 0);
}

/// STD-STATE-004: FromISR services
/// @relation(SRS-STATE-004)
#[test]
fn std_state_004_woken_flag_stays_clear_for_a_lower_priority_task() {
    let _guard = test_lock();
    reset_isr_records();
    make_binary_semaphore(&SEM);
    spawn_static(waiter_task, c"low", 1);
    spawn_static(interrupted_high_task, c"high", 2);
    vTaskStartScheduler();
    assert!(REACHED_END.load(Ordering::SeqCst));
    assert_eq!(GIVE_CODE.load(Ordering::SeqCst), pdPASS);
    assert_eq!(WOKEN.load(Ordering::SeqCst), pdFALSE);
    assert!(!WAITER_PIN_AFTER_IRQ.load(Ordering::SeqCst));
    assert_eq!(ELAPSED.load(Ordering::SeqCst), 0);
    assert_eq!(ASSERTS.load(Ordering::SeqCst), 0);
}

/// STD-STATE-004: FromISR services
/// @relation(SRS-STATE-004)
#[test]
fn std_state_004_woken_flag_reports_only_the_give_that_readied_the_task() {
    let _guard = test_lock();
    reset_isr_records();
    make_binary_semaphore(&SEM);
    make_binary_semaphore(&SPARE_SEM);
    spawn_static(waiter_task, c"high", 2);
    spawn_static(interrupted_low_two_gives_task, c"low", 1);
    vTaskStartScheduler();
    assert!(REACHED_END.load(Ordering::SeqCst));
    assert_eq!(GIVE_CODE.load(Ordering::SeqCst), pdPASS);
    assert_eq!(WOKEN.load(Ordering::SeqCst), pdTRUE);
    assert_eq!(SPARE_CODE.load(Ordering::SeqCst), pdPASS);
    assert_eq!(SPARE_WOKEN.load(Ordering::SeqCst), pdFALSE);
    assert!(WAITER_PIN_AFTER_IRQ.load(Ordering::SeqCst));
}

/// STD-STATE-004: FromISR services
/// @relation(SRS-STATE-004)
#[test]
fn std_state_004_from_isr_give_outside_an_interrupt_is_not_accepted() {
    let _guard = test_lock();
    reset_isr_records();
    make_binary_semaphore(&SEM);

    let asserts = ASSERT_HITS.load(Ordering::SeqCst);
    give_from_isr();
    assert_eq!(ASSERT_HITS.load(Ordering::SeqCst).wrapping_sub(asserts), 1);
    assert_eq!(GIVE_CODE.load(Ordering::SeqCst), errQUEUE_FULL);
    assert_eq!(WOKEN.load(Ordering::SeqCst), pdFALSE);
    assert_eq!(xSemaphoreTake(SEM.load(Ordering::SeqCst), 0), pdFALSE);

    GIVE_CODE.store(UNSET, Ordering::SeqCst);
    WOKEN.store(UNSET, Ordering::SeqCst);
    spawn_static(give_from_isr_in_task_context, c"task", 1);
    vTaskStartScheduler();
    assert!(REACHED_END.load(Ordering::SeqCst));
    assert_eq!(ASSERTS.load(Ordering::SeqCst), 1);
    assert_eq!(GIVE_CODE.load(Ordering::SeqCst), errQUEUE_FULL);
    assert_eq!(WOKEN.load(Ordering::SeqCst), pdFALSE);
    assert_eq!(CODE.load(Ordering::SeqCst), pdFALSE);
}

static PIN_AT_STIMULUS: AtomicBool = AtomicBool::new(true);
static PIN_AFTER_INNER_RESUME: AtomicBool = AtomicBool::new(true);
static PIN_AFTER_RESUME: AtomicBool = AtomicBool::new(false);

fn reset_suspend_records() {
    reset_isr_records();
    PIN_AT_STIMULUS.store(true, Ordering::SeqCst);
    PIN_AFTER_INNER_RESUME.store(true, Ordering::SeqCst);
    PIN_AFTER_RESUME.store(false, Ordering::SeqCst);
}

fn record_resume() {
    PIN_AT_STIMULUS.store(WAITER_PIN.load(Ordering::SeqCst), Ordering::SeqCst);
    xTaskResumeAll();
    PIN_AFTER_RESUME.store(WAITER_PIN.load(Ordering::SeqCst), Ordering::SeqCst);
    REACHED_END.store(true, Ordering::SeqCst);
}

/// Low-priority task that holds the scheduler suspended across the give.
extern "C" fn give_while_suspended_task(_arg: *mut c_void) {
    vTaskSuspendAll();
    GIVE_CODE.store(xSemaphoreGive(SEM.load(Ordering::SeqCst)), Ordering::SeqCst);
    record_resume();
    vTaskEndScheduler();
}

extern "C" fn give_while_suspended_twice_task(_arg: *mut c_void) {
    vTaskSuspendAll();
    vTaskSuspendAll();
    GIVE_CODE.store(xSemaphoreGive(SEM.load(Ordering::SeqCst)), Ordering::SeqCst);
    xTaskResumeAll();
    PIN_AFTER_INNER_RESUME.store(WAITER_PIN.load(Ordering::SeqCst), Ordering::SeqCst);
    record_resume();
    vTaskEndScheduler();
}

extern "C" fn interrupt_give_while_suspended_task(_arg: *mut c_void) {
    vTaskSuspendAll();
    gpio_interrupt(give_from_isr);
    record_resume();
    vTaskEndScheduler();
}

/// Higher-priority task that becomes ready when its 2-tick delay ends.
extern "C" fn delayed_high_task(_arg: *mut c_void) {
    vTaskDelay(2);
    WAITER_PIN.store(true, Ordering::SeqCst);
}

extern "C" fn ticks_while_suspended_task(_arg: *mut c_void) {
    vTaskSuspendAll();
    for _ in 0..5 {
        xPortSysTickHandler();
    }
    record_resume();
    vTaskEndScheduler();
}

/// STD-STATE-005: No switch while suspended
/// @relation(SRS-STATE-005)
#[test]
fn std_state_005_readied_task_waits_for_resume() {
    let _guard = test_lock();
    reset_suspend_records();
    make_binary_semaphore(&SEM);
    spawn_static(waiter_task, c"high", 2);
    spawn_static(give_while_suspended_task, c"low", 1);
    vTaskStartScheduler();
    assert!(REACHED_END.load(Ordering::SeqCst));
    assert_eq!(GIVE_CODE.load(Ordering::SeqCst), pdPASS);
    assert!(!PIN_AT_STIMULUS.load(Ordering::SeqCst));
    assert!(PIN_AFTER_RESUME.load(Ordering::SeqCst));
    assert_eq!(WAITER_TAKE.load(Ordering::SeqCst), pdPASS);
}

/// STD-STATE-005: No switch while suspended
/// @relation(SRS-STATE-005)
#[test]
fn std_state_005_nested_suspension_holds_until_the_last_resume() {
    let _guard = test_lock();
    reset_suspend_records();
    make_binary_semaphore(&SEM);
    spawn_static(waiter_task, c"high", 2);
    spawn_static(give_while_suspended_twice_task, c"low", 1);
    vTaskStartScheduler();
    assert!(REACHED_END.load(Ordering::SeqCst));
    assert!(!PIN_AFTER_INNER_RESUME.load(Ordering::SeqCst));
    assert!(!PIN_AT_STIMULUS.load(Ordering::SeqCst));
    assert!(PIN_AFTER_RESUME.load(Ordering::SeqCst));
}

/// STD-STATE-005: No switch while suspended
/// @relation(SRS-STATE-005)
#[test]
fn std_state_005_interrupt_give_does_not_switch_while_suspended() {
    let _guard = test_lock();
    reset_suspend_records();
    make_binary_semaphore(&SEM);
    spawn_static(waiter_task, c"high", 2);
    spawn_static(interrupt_give_while_suspended_task, c"low", 1);
    vTaskStartScheduler();
    assert!(REACHED_END.load(Ordering::SeqCst));
    assert_eq!(GIVE_CODE.load(Ordering::SeqCst), pdPASS);
    assert!(!PIN_AT_STIMULUS.load(Ordering::SeqCst));
    assert!(PIN_AFTER_RESUME.load(Ordering::SeqCst));
}

/// STD-STATE-005: No switch while suspended
/// @relation(SRS-STATE-005)
#[test]
fn std_state_005_tick_does_not_switch_while_suspended() {
    let _guard = test_lock();
    reset_suspend_records();
    spawn_static(delayed_high_task, c"high", 2);
    spawn_static(ticks_while_suspended_task, c"low", 1);
    vTaskStartScheduler();
    assert!(REACHED_END.load(Ordering::SeqCst));
    assert!(!PIN_AT_STIMULUS.load(Ordering::SeqCst));
    assert!(PIN_AFTER_RESUME.load(Ordering::SeqCst));
}

static STATE_BEFORE_START_SUSPENDED: AtomicI32 = AtomicI32::new(UNSET);

/// STD-STATE-006: Scheduler state query
/// @relation(SRS-STATE-006)
///
/// The reference values are those of `task.h` in the FreeRTOS Kernel V11.3.3 reference:
/// suspended is 0, not started is 1, and running is 2.
#[test]
fn std_state_006_query_reports_the_reference_values() {
    let _guard = test_lock();
    STATE_IN_TASK.store(UNSET, Ordering::SeqCst);
    STATE_SUSPENDED.store(UNSET, Ordering::SeqCst);
    STATE_RESUMED.store(UNSET, Ordering::SeqCst);

    let before_start = xTaskGetSchedulerState();
    vTaskSuspendAll();
    STATE_BEFORE_START_SUSPENDED.store(xTaskGetSchedulerState(), Ordering::SeqCst);
    xTaskResumeAll();
    spawn_static(four_states_task, c"query", 1);
    vTaskStartScheduler();

    assert_eq!(before_start, 1);
    assert_eq!(STATE_BEFORE_START_SUSPENDED.load(Ordering::SeqCst), 1);
    assert_eq!(STATE_IN_TASK.load(Ordering::SeqCst), 2);
    assert_eq!(STATE_SUSPENDED.load(Ordering::SeqCst), 0);
    assert_eq!(STATE_RESUMED.load(Ordering::SeqCst), 2);
    assert_eq!(taskSCHEDULER_NOT_STARTED, 1);
    assert_eq!(taskSCHEDULER_RUNNING, 2);
    assert_eq!(taskSCHEDULER_SUSPENDED, 0);
}

const SERVICES: usize = 6;
static SERVICE_CODE: [AtomicI32; SERVICES] = [const { AtomicI32::new(UNSET) }; SERVICES];
static SERVICE_TICKS: [AtomicU32; SERVICES] = [const { AtomicU32::new(u32::MAX) }; SERVICES];
static WAIT_TICKS: AtomicU32 = AtomicU32::new(0);
static FOREVER_RETURNED_EARLY: AtomicBool = AtomicBool::new(true);
static FOREVER_ITEM: AtomicU32 = AtomicU32::new(0);

fn reset_timeout_records() {
    reset_isr_records();
    for index in 0..SERVICES {
        SERVICE_CODE[index].store(UNSET, Ordering::SeqCst);
        SERVICE_TICKS[index].store(u32::MAX, Ordering::SeqCst);
    }
    FOREVER_RETURNED_EARLY.store(true, Ordering::SeqCst);
    FOREVER_ITEM.store(0, Ordering::SeqCst);
}

/// Run one wait and record its return value and the ticks the task was away.
fn timed(index: usize, wait: impl FnOnce() -> i32) {
    let begin = xTaskGetTickCount();
    let code = wait();
    SERVICE_TICKS[index].store(xTaskGetTickCount().wrapping_sub(begin), Ordering::SeqCst);
    SERVICE_CODE[index].store(code, Ordering::SeqCst);
}

/// Calls xQueueReceive on the empty queue with the timeout under check.
extern "C" fn receive_timeout_task(_arg: *mut c_void) {
    let ticks = WAIT_TICKS.load(Ordering::SeqCst);
    timed(0, || receive_from_empty_queue(ticks));
    REACHED_END.store(true, Ordering::SeqCst);
    vTaskEndScheduler();
}

/// Waits 8 ticks in turn on a direct delay, a queue, a semaphore, a notification, and a full queue.
extern "C" fn each_service_times_out_task(_arg: *mut c_void) {
    let queue = QUEUE.load(Ordering::SeqCst) as QueueHandle_t;
    let item = 7u32;
    let mut value = 0u32;
    timed(0, || {
        vTaskDelay(8);
        0
    });
    timed(1, || receive_from_empty_queue(8));
    timed(2, || xSemaphoreTake(SEM.load(Ordering::SeqCst), 8));
    timed(3, || xTaskNotifyWait(0, 0, &mut value, 8));
    timed(4, || ulTaskNotifyTake(pdTRUE, 8) as i32);
    GIVE_CODE.store(xQueueSend(queue, (&raw const item).cast(), 0), Ordering::SeqCst);
    timed(5, || xQueueSend(queue, (&raw const item).cast(), 8));
    REACHED_END.store(true, Ordering::SeqCst);
    vTaskEndScheduler();
}

/// Waits on the empty queue with portMAX_DELAY.
extern "C" fn receive_forever_task(_arg: *mut c_void) {
    let mut item = 0u32;
    let queue = QUEUE.load(Ordering::SeqCst) as QueueHandle_t;
    let code = xQueueReceive(queue, (&raw mut item).cast(), portMAX_DELAY);
    FOREVER_ITEM.store(item, Ordering::SeqCst);
    CODE.store(code, Ordering::SeqCst);
}

/// Lets 1000 ticks pass, records whether the forever wait is still in force, then ends it with a send.
extern "C" fn end_forever_wait_task(_arg: *mut c_void) {
    let queue = QUEUE.load(Ordering::SeqCst) as QueueHandle_t;
    let item = 42u32;
    vTaskDelay(1000);
    FOREVER_RETURNED_EARLY.store(CODE.load(Ordering::SeqCst) != UNSET, Ordering::SeqCst);
    GIVE_CODE.store(xQueueSend(queue, (&raw const item).cast(), 0), Ordering::SeqCst);
    REACHED_END.store(true, Ordering::SeqCst);
    vTaskEndScheduler();
}

fn run_receive_timeout(ticks: u32) -> (i32, u32) {
    let _guard = test_lock();
    reset_timeout_records();
    make_empty_queue();
    WAIT_TICKS.store(ticks, Ordering::SeqCst);
    spawn_static(receive_timeout_task, c"timeout", 1);
    vTaskStartScheduler();
    assert!(REACHED_END.load(Ordering::SeqCst));
    (
        SERVICE_CODE[0].load(Ordering::SeqCst),
        SERVICE_TICKS[0].load(Ordering::SeqCst),
    )
}

/// STD-STATE-007: Blocking timeout
/// @relation(SRS-STATE-007)
#[test]
fn std_state_007_receive_times_out_after_eight_ticks() {
    assert_eq!(run_receive_timeout(8), (errQUEUE_EMPTY, 8));
}

/// STD-STATE-007: Blocking timeout
/// @relation(SRS-STATE-007)
#[test]
fn std_state_007_receive_timeout_boundaries() {
    assert_eq!(run_receive_timeout(0), (errQUEUE_EMPTY, 0));
    assert_eq!(run_receive_timeout(1), (errQUEUE_EMPTY, 1));
}

/// STD-STATE-007: Blocking timeout
/// @relation(SRS-STATE-007)
///
/// The timeout results are those the FreeRTOS Kernel V11.3.3 reference defines for each service.
#[test]
fn std_state_007_each_service_waits_its_tick_count_and_reports_timeout() {
    let _guard = test_lock();
    reset_timeout_records();
    make_empty_queue();
    make_binary_semaphore(&SEM);
    spawn_static(each_service_times_out_task, c"services", 1);
    vTaskStartScheduler();
    assert!(REACHED_END.load(Ordering::SeqCst));
    assert_eq!(GIVE_CODE.load(Ordering::SeqCst), pdPASS);
    let expected = [0, errQUEUE_EMPTY, pdFALSE, pdFALSE, 0, errQUEUE_FULL];
    for (index, code) in expected.into_iter().enumerate() {
        assert_eq!(SERVICE_CODE[index].load(Ordering::SeqCst), code, "service {index}");
        assert_eq!(SERVICE_TICKS[index].load(Ordering::SeqCst), 8, "service {index}");
    }
}

/// STD-STATE-007: Blocking timeout
/// @relation(SRS-STATE-007)
#[test]
fn std_state_007_port_max_delay_waits_until_the_event() {
    let _guard = test_lock();
    reset_timeout_records();
    make_empty_queue();
    spawn_static(receive_forever_task, c"forever", 2);
    spawn_static(end_forever_wait_task, c"sender", 1);
    vTaskStartScheduler();
    assert!(REACHED_END.load(Ordering::SeqCst));
    assert!(!FOREVER_RETURNED_EARLY.load(Ordering::SeqCst));
    assert_eq!(GIVE_CODE.load(Ordering::SeqCst), pdPASS);
    assert_eq!(CODE.load(Ordering::SeqCst), pdPASS);
    assert_eq!(FOREVER_ITEM.load(Ordering::SeqCst), 42);
}
