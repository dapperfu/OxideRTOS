//! Host verification for SRS-TMR-001, written from the requirement text and STD-TMR-001.
//!
//! @relation(SRS-TMR-001)
//!
//! SRS-TMR-001: When configUSE_TIMERS equals 1, the OxideRTOS CSCI shall run timer callbacks in the
//! timer service task and not in the task or interrupt that issued the timer command.

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    configUSE_TIMERS, pdFALSE, pdPASS, set_preemption, test_lock, tmrCOMMAND_START_FROM_ISR,
    vPortSimulateInterruptEnter, vPortSimulateInterruptExit, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler,
    xTaskCreate, xTaskGetCurrentTaskHandle, xTaskGetHandle, xTaskGetTickCountFromISR, xTimerCreate,
    xTimerGenericCommand, xTimerStart, BaseType_t, TaskHandle_t, TimerHandle_t,
};

static TIMER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static COMMANDER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static SERVICE: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static CALLBACK_TASK: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static CALLS: AtomicU32 = AtomicU32::new(0);
static CALLS_DURING_COMMAND: AtomicU32 = AtomicU32::new(u32::MAX);
static IN_INTERRUPT: AtomicBool = AtomicBool::new(false);
static CALLBACK_IN_INTERRUPT: AtomicBool = AtomicBool::new(false);
static ISR_RESULT: AtomicU32 = AtomicU32::new(0);

fn reset_marks() {
    TIMER.store(core::ptr::null_mut(), Ordering::SeqCst);
    COMMANDER.store(core::ptr::null_mut(), Ordering::SeqCst);
    SERVICE.store(core::ptr::null_mut(), Ordering::SeqCst);
    CALLBACK_TASK.store(core::ptr::null_mut(), Ordering::SeqCst);
    CALLS.store(0, Ordering::SeqCst);
    CALLS_DURING_COMMAND.store(u32::MAX, Ordering::SeqCst);
    IN_INTERRUPT.store(false, Ordering::SeqCst);
    CALLBACK_IN_INTERRUPT.store(false, Ordering::SeqCst);
    ISR_RESULT.store(0, Ordering::SeqCst);
}

extern "C" fn record_callback(_timer: TimerHandle_t) {
    CALLBACK_TASK.store(xTaskGetCurrentTaskHandle(), Ordering::SeqCst);
    CALLBACK_IN_INTERRUPT.store(IN_INTERRUPT.load(Ordering::SeqCst), Ordering::SeqCst);
    CALLS.fetch_add(1, Ordering::SeqCst);
}

extern "C" fn task_commander(_arg: *mut c_void) {
    COMMANDER.store(xTaskGetCurrentTaskHandle(), Ordering::SeqCst);
    SERVICE.store(xTaskGetHandle(c"Tmr Svc".as_ptr()), Ordering::SeqCst);
    let timer = TIMER.load(Ordering::SeqCst) as TimerHandle_t;
    let code = xTimerStart(timer, 0);
    CALLS_DURING_COMMAND.store(CALLS.load(Ordering::SeqCst), Ordering::SeqCst);
    if code == pdPASS {
        vTaskDelay(5);
    }
    vTaskEndScheduler();
}

extern "C" fn interrupt_commander(_arg: *mut c_void) {
    COMMANDER.store(xTaskGetCurrentTaskHandle(), Ordering::SeqCst);
    SERVICE.store(xTaskGetHandle(c"Tmr Svc".as_ptr()), Ordering::SeqCst);
    let timer = TIMER.load(Ordering::SeqCst) as TimerHandle_t;
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    IN_INTERRUPT.store(true, Ordering::SeqCst);
    // xTimerStartFromISR in the reference expands to this generic command.
    let code = xTimerGenericCommand(
        timer,
        tmrCOMMAND_START_FROM_ISR,
        xTaskGetTickCountFromISR(),
        &mut woken,
        0,
    );
    CALLS_DURING_COMMAND.store(CALLS.load(Ordering::SeqCst), Ordering::SeqCst);
    IN_INTERRUPT.store(false, Ordering::SeqCst);
    vPortSimulateInterruptExit();
    ISR_RESULT.store(code as u32, Ordering::SeqCst);
    vTaskDelay(5);
    vTaskEndScheduler();
}

fn spawn(entry: extern "C" fn(*mut c_void), label: &core::ffi::CStr) {
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    let code = xTaskCreate(Some(entry), label.as_ptr(), 2048, core::ptr::null_mut(), 1, &mut handle);
    assert_eq!(code, pdPASS);
}

#[test]
fn configuration_enables_timers() {
    assert_eq!(configUSE_TIMERS, 1);
}

#[test]
fn callback_from_task_command_runs_in_timer_service_task() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    let timer = xTimerCreate(
        c"t001".as_ptr(),
        2,
        pdFALSE,
        core::ptr::null_mut(),
        Some(record_callback),
    );
    assert!(!timer.is_null());
    TIMER.store(timer, Ordering::SeqCst);
    spawn(task_commander, c"commander");
    vTaskStartScheduler();

    let callback_task = CALLBACK_TASK.load(Ordering::SeqCst);
    let commander = COMMANDER.load(Ordering::SeqCst);
    let service = SERVICE.load(Ordering::SeqCst);
    assert_eq!(CALLS.load(Ordering::SeqCst), 1, "callback ran once");
    assert_eq!(
        CALLS_DURING_COMMAND.load(Ordering::SeqCst),
        0,
        "callback did not run inside xTimerStart"
    );
    assert!(!service.is_null(), "timer service task exists");
    assert!(!callback_task.is_null());
    assert_ne!(callback_task, commander, "callback not in commanding task");
    assert_eq!(callback_task, service, "callback in timer service task");
}

#[test]
fn callback_from_interrupt_command_runs_in_timer_service_task_after_interrupt() {
    let _guard = test_lock();
    reset_marks();
    set_preemption(true);
    let timer = xTimerCreate(
        c"t001i".as_ptr(),
        2,
        pdFALSE,
        core::ptr::null_mut(),
        Some(record_callback),
    );
    assert!(!timer.is_null());
    TIMER.store(timer, Ordering::SeqCst);
    spawn(interrupt_commander, c"isr-cmd");
    vTaskStartScheduler();

    let callback_task = CALLBACK_TASK.load(Ordering::SeqCst);
    let commander = COMMANDER.load(Ordering::SeqCst);
    let service = SERVICE.load(Ordering::SeqCst);
    assert_eq!(ISR_RESULT.load(Ordering::SeqCst), pdPASS as u32);
    assert_eq!(CALLS.load(Ordering::SeqCst), 1, "callback ran once");
    assert_eq!(
        CALLS_DURING_COMMAND.load(Ordering::SeqCst),
        0,
        "callback did not run inside the interrupt"
    );
    assert!(
        !CALLBACK_IN_INTERRUPT.load(Ordering::SeqCst),
        "callback ran after the interrupt returned"
    );
    assert!(!service.is_null());
    assert_ne!(callback_task, commander, "callback not in interrupted task");
    assert_eq!(callback_task, service, "callback in timer service task");
}
