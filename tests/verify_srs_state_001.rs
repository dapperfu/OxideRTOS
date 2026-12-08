//! Host verification for SRS-STATE-001, written from the requirement text and STD-STATE-001.
//!
//! @relation(SRS-STATE-001)
//!
//! SRS-STATE-001: The OxideRTOS CSCI shall distinguish the states Before Scheduler Start, Task Context,
//! Scheduler Suspended, and Interrupt Context.
//!
//! The GPIO interrupt of STD-STATE-001 is the host simulated interrupt. Interrupt Context is shown by the
//! kernel treating the same FromISR call differently inside and outside that interrupt.

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static RUNNING: AtomicU32 = AtomicU32::new(u32::MAX);
static SUSPENDED: AtomicU32 = AtomicU32::new(u32::MAX);
static ISR_ASSERTS: AtomicU32 = AtomicU32::new(u32::MAX);
static TASK_ASSERTS: AtomicU32 = AtomicU32::new(u32::MAX);
static ISR_STATE: AtomicU32 = AtomicU32::new(u32::MAX);

extern "C" fn probe(_arg: *mut c_void) {
    RUNNING.store(xTaskGetSchedulerState() as u32, SeqCst);
    vTaskSuspendAll();
    SUSPENDED.store(xTaskGetSchedulerState() as u32, SeqCst);
    let _ = xTaskResumeAll();

    let before = ASSERT_HITS.load(SeqCst);
    vPortSimulateInterruptEnter();
    let _ = xTaskGetTickCountFromISR();
    ISR_STATE.store(xTaskGetSchedulerState() as u32, SeqCst);
    vPortSimulateInterruptExit();
    ISR_ASSERTS.store(ASSERT_HITS.load(SeqCst) - before, SeqCst);

    let before = ASSERT_HITS.load(SeqCst);
    let _ = xTaskGetTickCountFromISR();
    TASK_ASSERTS.store(ASSERT_HITS.load(SeqCst) - before, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn the_four_states_are_told_apart() {
    let _guard = test_lock();
    let not_started = xTaskGetSchedulerState();
    assert_eq!(
        xTaskCreate(
            Some(probe),
            c"probe".as_ptr(),
            1024,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    let running = RUNNING.load(SeqCst) as BaseType_t;
    let suspended = SUSPENDED.load(SeqCst) as BaseType_t;
    assert_eq!(not_started, taskSCHEDULER_NOT_STARTED);
    assert_eq!(running, taskSCHEDULER_RUNNING);
    assert_eq!(suspended, taskSCHEDULER_SUSPENDED);
    assert!(not_started != running && running != suspended && not_started != suspended);
    // Inside the interrupt the scheduler is still running; the FromISR read is accepted there only.
    assert_eq!(ISR_STATE.load(SeqCst) as BaseType_t, taskSCHEDULER_RUNNING);
    assert_eq!(ISR_ASSERTS.load(SeqCst), 0);
    assert_eq!(TASK_ASSERTS.load(SeqCst), 1);
}
