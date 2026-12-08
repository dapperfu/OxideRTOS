//! Host verification for LLR-TMR-003-01, written from the requirement text and STD-TMR-003-01.
//!
//! @relation(LLR-TMR-003-01)
//!
//! LLR-TMR-003-01: The OxideRTOS CSCI shall enqueue xTimerStart to the timer service task and return the
//! command-queue result the FreeRTOS Kernel V11.3.3 reference describes.

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use oxide_rtos::config::configTIMER_QUEUE_LENGTH;
use oxide_rtos::{
    pdFAIL, pdFALSE, pdPASS, set_preemption, taskSCHEDULER_RUNNING, test_lock, tmrCOMMAND_START_FROM_ISR,
    vPortSimulateInterruptEnter, vPortSimulateInterruptExit, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler,
    xTaskCreate, xTaskGetSchedulerState, xTaskGetTickCount, xTaskGetTickCountFromISR, xTimerCreate,
    xTimerGenericCommand, xTimerStart, BaseType_t, TimerHandle_t,
};
use std::sync::Mutex;

static TIMER: std::sync::atomic::AtomicPtr<c_void> = std::sync::atomic::AtomicPtr::new(core::ptr::null_mut());
static FIRED_AT: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static FIRED_WHILE_RUNNING: AtomicU32 = AtomicU32::new(0);
static START_TICK: AtomicU32 = AtomicU32::new(u32::MAX);
static START_CODE: AtomicI32 = AtomicI32::new(-99);

extern "C" fn record(_t: TimerHandle_t) {
    FIRED_AT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(xTaskGetTickCount());
    if xTaskGetSchedulerState() == taskSCHEDULER_RUNNING {
        FIRED_WHILE_RUNNING.fetch_add(1, Ordering::SeqCst);
    }
}

fn reset_marks() {
    FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()).clear();
    FIRED_WHILE_RUNNING.store(0, Ordering::SeqCst);
    START_TICK.store(u32::MAX, Ordering::SeqCst);
    START_CODE.store(-99, Ordering::SeqCst);
}

extern "C" fn window(_arg: *mut c_void) {
    vTaskDelay(12);
    vTaskEndScheduler();
}

extern "C" fn start_from_task(_arg: *mut c_void) {
    vTaskDelay(3);
    let timer = TIMER.load(Ordering::SeqCst) as TimerHandle_t;
    START_TICK.store(xTaskGetTickCount(), Ordering::SeqCst);
    START_CODE.store(xTimerStart(timer, 0), Ordering::SeqCst);
    vTaskDelay(10);
    vTaskEndScheduler();
}

extern "C" fn start_from_interrupt(_arg: *mut c_void) {
    vTaskDelay(2);
    let timer = TIMER.load(Ordering::SeqCst) as TimerHandle_t;
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    let now = xTaskGetTickCountFromISR();
    START_TICK.store(now, Ordering::SeqCst);
    // xTimerStartFromISR in the reference expands to this generic command.
    START_CODE.store(
        xTimerGenericCommand(timer, tmrCOMMAND_START_FROM_ISR, now, &mut woken, 0),
        Ordering::SeqCst,
    );
    vPortSimulateInterruptExit();
    vTaskDelay(10);
    vTaskEndScheduler();
}

fn spawn(entry: extern "C" fn(*mut c_void)) {
    let code = xTaskCreate(
        Some(entry),
        c"driver".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
}

fn one_shot(period: u32) -> TimerHandle_t {
    let timer = xTimerCreate(c"t".as_ptr(), period, pdFALSE, core::ptr::null_mut(), Some(record));
    assert!(!timer.is_null());
    TIMER.store(timer, Ordering::SeqCst);
    timer
}

#[test]
fn start_before_scheduler_returns_pass_and_takes_effect_when_scheduler_runs() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    let timer = one_shot(5);
    assert_eq!(xTimerStart(timer, 0), pdPASS, "room in the command queue");
    assert!(
        FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()).is_empty(),
        "no callback before the scheduler starts"
    );
    spawn(window);
    vTaskStartScheduler();
    assert_eq!(
        *FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()),
        vec![5],
        "one period after the start at tick 0"
    );
    assert_eq!(
        FIRED_WHILE_RUNNING.load(Ordering::SeqCst),
        1,
        "callback ran with the scheduler running"
    );
}

#[test]
fn start_from_task_returns_pass_and_expires_one_period_later() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    one_shot(5);
    spawn(start_from_task);
    vTaskStartScheduler();
    assert_eq!(START_CODE.load(Ordering::SeqCst), pdPASS);
    let start = START_TICK.load(Ordering::SeqCst);
    assert_eq!(start, 3);
    assert_eq!(*FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()), vec![start + 5]);
}

#[test]
fn start_from_interrupt_returns_pass_and_expires_one_period_later() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    one_shot(5);
    spawn(start_from_interrupt);
    vTaskStartScheduler();
    assert_eq!(START_CODE.load(Ordering::SeqCst), pdPASS);
    let start = START_TICK.load(Ordering::SeqCst);
    assert_eq!(start, 2);
    assert_eq!(*FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()), vec![start + 5]);
}

#[test]
fn start_with_full_command_queue_and_no_wait_returns_fail() {
    let _guard = test_lock();
    reset_marks();
    let timer = one_shot(5);
    // Before the scheduler starts the timer service task cannot drain the queue.
    for _ in 0..configTIMER_QUEUE_LENGTH {
        assert_eq!(xTimerStart(timer, 0), pdPASS, "room in the command queue");
    }
    assert_eq!(xTimerStart(timer, 0), pdFAIL, "full command queue with zero wait");
}
