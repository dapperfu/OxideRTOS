//! Host verification for SRS-STATE-002, written from the requirement text and STD-STATE-002.
//!
//! @relation(SRS-STATE-002)
//!
//! SRS-STATE-002: The OxideRTOS CSCI shall use vTaskStartScheduler as the transition from Before
//! Scheduler Start to Task Context, without returning from that service while the scheduler is running
//! except for the failure conditions the FreeRTOS Kernel V11.3.3 reference states.
//!
//! The host build always supplies idle-task and timer-task memory, so the alternate image of
//! STD-STATE-002 that omits idle-task memory is not built here. This file covers the qualified-image
//! path. The host ends a run with vTaskEndScheduler, which is the only way back to the caller here.

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static RETURNED: AtomicU32 = AtomicU32::new(0);
static RAN: AtomicU32 = AtomicU32::new(0);
static SEEN_RETURNED: AtomicU32 = AtomicU32::new(u32::MAX);
static STATE_IN_TASK: AtomicU32 = AtomicU32::new(u32::MAX);
static TICKS: AtomicU32 = AtomicU32::new(0);

extern "C" fn body(_arg: *mut c_void) {
    RAN.store(1, SeqCst);
    STATE_IN_TASK.store(xTaskGetSchedulerState() as u32, SeqCst);
    // Run for 100 ticks of Task Context, per STD-STATE-002.
    vTaskDelay(60);
    for _ in 0..40 {
        xPortSysTickHandler();
    }
    TICKS.store(xTaskGetTickCount(), SeqCst);
    SEEN_RETURNED.store(RETURNED.load(SeqCst), SeqCst);
    vTaskEndScheduler();
}

#[test]
fn start_enters_task_context_and_does_not_return_while_running() {
    let _guard = test_lock();
    RETURNED.store(0, SeqCst);
    RAN.store(0, SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(body),
            c"body".as_ptr(),
            1024,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    // Creation is legal before start, and the body does not run before start.
    assert_eq!(RAN.load(SeqCst), 0);
    assert_eq!(xTaskGetSchedulerState(), taskSCHEDULER_NOT_STARTED);
    vTaskStartScheduler();
    RETURNED.store(1, SeqCst);
    assert_eq!(RAN.load(SeqCst), 1);
    assert_eq!(STATE_IN_TASK.load(SeqCst) as BaseType_t, taskSCHEDULER_RUNNING);
    assert_eq!(TICKS.load(SeqCst), 100);
    assert_eq!(SEEN_RETURNED.load(SeqCst), 0);
}
