//! Host verification for SRS-TMR-003, written from the requirement text. The child cases STD-TMR-003-01 to
//! STD-TMR-003-05 give the per-command expected results.
//!
//! @relation(SRS-TMR-003)
//!
//! SRS-TMR-003: The OxideRTOS CSCI shall enqueue xTimerStart, xTimerStop, xTimerReset, xTimerChangePeriod, and
//! xTimerDelete to the timer service task, returning the command-queue result the FreeRTOS Kernel V11.3.3
//! reference describes.

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicPtr, Ordering};
use oxide_rtos::config::configTIMER_QUEUE_LENGTH;
use oxide_rtos::{
    pdFAIL, pdFALSE, pdPASS, pdTRUE, set_preemption, test_lock, tmrCOMMAND_START_FROM_ISR, tmrCOMMAND_STOP_FROM_ISR,
    vPortSimulateInterruptEnter, vPortSimulateInterruptExit, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler,
    xTaskCreate, xTaskGetTickCount, xTaskGetTickCountFromISR, xTimerChangePeriod, xTimerCreate, xTimerDelete,
    xTimerGenericCommand, xTimerIsTimerActive, xTimerReset, xTimerStart, xTimerStop, BaseType_t, TimerHandle_t,
};
use std::sync::Mutex;

static TIMER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static FIRED_AT: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static CODES: Mutex<Vec<(&'static str, BaseType_t)>> = Mutex::new(Vec::new());
static ACTIVE_AT_START: AtomicI32 = AtomicI32::new(-99);
static WOKEN: AtomicI32 = AtomicI32::new(-99);

extern "C" fn record(_t: TimerHandle_t) {
    FIRED_AT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(xTaskGetTickCount());
}

fn reset_marks() {
    FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()).clear();
    CODES.lock().unwrap_or_else(|e| e.into_inner()).clear();
    ACTIVE_AT_START.store(-99, Ordering::SeqCst);
    WOKEN.store(-99, Ordering::SeqCst);
}

fn code(tag: &'static str, value: BaseType_t) {
    CODES.lock().unwrap_or_else(|e| e.into_inner()).push((tag, value));
}

fn codes() -> Vec<(&'static str, BaseType_t)> {
    CODES.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn fired() -> Vec<u32> {
    FIRED_AT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn timer() -> TimerHandle_t {
    TIMER.load(Ordering::SeqCst) as TimerHandle_t
}

fn new_timer(period: u32) -> TimerHandle_t {
    let t = xTimerCreate(c"t".as_ptr(), period, pdFALSE, core::ptr::null_mut(), Some(record));
    assert!(!t.is_null());
    TIMER.store(t, Ordering::SeqCst);
    t
}

fn spawn(entry: extern "C" fn(*mut c_void)) {
    let rc = xTaskCreate(
        Some(entry),
        c"driver".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(rc, pdPASS);
}

extern "C" fn all_five_from_task(_arg: *mut c_void) {
    // One-shot timer of 10 ticks.
    code("start", xTimerStart(timer(), 0)); // tick 0: due 10
    vTaskDelay(2);
    code("reset", xTimerReset(timer(), 0)); // tick 2: due 12
    vTaskDelay(1);
    code("change", xTimerChangePeriod(timer(), 5, 0)); // tick 3: due 8
    vTaskDelay(7);
    code("start2", xTimerStart(timer(), 0)); // tick 10: due 15
    vTaskDelay(1);
    code("stop", xTimerStop(timer(), 0)); // tick 11: dormant
    vTaskDelay(1);
    code("delete", xTimerDelete(timer(), 0)); // tick 12: gone
    vTaskDelay(13);
    vTaskEndScheduler();
}

#[test]
fn each_command_from_a_task_returns_pass_and_takes_effect_in_the_timer_service_task() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    new_timer(10);
    spawn(all_five_from_task);
    vTaskStartScheduler();
    assert_eq!(
        codes(),
        vec![
            ("start", pdPASS),
            ("reset", pdPASS),
            ("change", pdPASS),
            ("start2", pdPASS),
            ("stop", pdPASS),
            ("delete", pdPASS)
        ]
    );
    assert_eq!(
        fired(),
        vec![8],
        "change period applied; the later start was stopped; nothing after delete"
    );
}

extern "C" fn read_active(_arg: *mut c_void) {
    ACTIVE_AT_START.store(xTimerIsTimerActive(timer()), Ordering::SeqCst);
    vTaskDelay(8);
    vTaskEndScheduler();
}

#[test]
fn command_before_scheduler_is_queued_and_takes_effect_when_scheduler_starts() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    let t = new_timer(5);
    assert_eq!(xTimerStart(t, 0), pdPASS);
    assert_eq!(
        xTimerIsTimerActive(t),
        pdFALSE,
        "the command waits in the queue for the timer service task"
    );
    assert!(fired().is_empty());
    spawn(read_active);
    vTaskStartScheduler();
    assert_eq!(
        ACTIVE_AT_START.load(Ordering::SeqCst),
        pdTRUE,
        "applied once the scheduler runs"
    );
    assert_eq!(fired(), vec![5]);
}

#[test]
fn every_command_returns_fail_when_the_queue_is_full_and_no_wait_is_given() {
    let _guard = test_lock();
    reset_marks();
    let t = new_timer(5);
    let spare = new_timer(5);
    for _ in 0..configTIMER_QUEUE_LENGTH {
        assert_eq!(xTimerStop(t, 0), pdPASS, "room in the command queue");
    }
    assert_eq!(xTimerStart(t, 0), pdFAIL, "start");
    assert_eq!(xTimerStop(t, 0), pdFAIL, "stop");
    assert_eq!(xTimerReset(t, 0), pdFAIL, "reset");
    assert_eq!(xTimerChangePeriod(t, 7, 0), pdFAIL, "change period");
    assert_eq!(xTimerDelete(spare, 0), pdFAIL, "delete");
}

extern "C" fn from_interrupt(_arg: *mut c_void) {
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    // xTimerStartFromISR and xTimerStopFromISR in the reference expand to these generic commands.
    code(
        "start-isr",
        xTimerGenericCommand(
            timer(),
            tmrCOMMAND_START_FROM_ISR,
            xTaskGetTickCountFromISR(),
            &mut woken,
            0,
        ),
    );
    WOKEN.store(woken, Ordering::SeqCst);
    vPortSimulateInterruptExit();
    vTaskDelay(2);
    let mut woken2: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    code(
        "stop-isr",
        xTimerGenericCommand(timer(), tmrCOMMAND_STOP_FROM_ISR, 0, &mut woken2, 0),
    );
    vPortSimulateInterruptExit();
    vTaskDelay(10);
    vTaskEndScheduler();
}

#[test]
fn interrupt_commands_return_pass_and_wake_the_higher_priority_timer_service_task() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    new_timer(5);
    spawn(from_interrupt);
    vTaskStartScheduler();
    assert_eq!(codes(), vec![("start-isr", pdPASS), ("stop-isr", pdPASS)]);
    assert_eq!(
        WOKEN.load(Ordering::SeqCst),
        pdTRUE,
        "timer service task outranks the interrupted task"
    );
    assert!(fired().is_empty(), "stopped at tick 2, before expiry at tick 5");
}
