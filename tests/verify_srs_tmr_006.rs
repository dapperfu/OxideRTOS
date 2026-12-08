//! Host verification for SRS-TMR-006, written from the requirement text and STD-TMR-006.
//!
//! @relation(SRS-TMR-006)
//!
//! SRS-TMR-006: The OxideRTOS CSCI shall run the function given to xTimerPendFunctionCall in the timer service
//! task, as the FreeRTOS Kernel V11.3.3 reference describes.

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, set_preemption, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate,
    xTaskGetCurrentTaskHandle, xTaskGetHandle, xTimerPendFunctionCall,
};

static CALLER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static SERVICE: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static RAN_ON: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static GOT_ARG1: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static GOT_ARG2: AtomicU32 = AtomicU32::new(0);
static CALLS: AtomicU32 = AtomicU32::new(0);
static CALLS_DURING_PEND: AtomicU32 = AtomicU32::new(u32::MAX);
static PEND_CODE: AtomicI32 = AtomicI32::new(-99);

const ARG2: u32 = 0xA5A5_1234;
static ARG1_TARGET: u32 = 77;

extern "C" fn pended(arg1: *mut c_void, arg2: u32) {
    RAN_ON.store(xTaskGetCurrentTaskHandle(), Ordering::SeqCst);
    GOT_ARG1.store(arg1, Ordering::SeqCst);
    GOT_ARG2.store(arg2, Ordering::SeqCst);
    CALLS.fetch_add(1, Ordering::SeqCst);
}

extern "C" fn caller(_arg: *mut c_void) {
    CALLER.store(xTaskGetCurrentTaskHandle(), Ordering::SeqCst);
    SERVICE.store(xTaskGetHandle(c"Tmr Svc".as_ptr()), Ordering::SeqCst);
    let arg1 = &ARG1_TARGET as *const u32 as *mut c_void;
    PEND_CODE.store(xTimerPendFunctionCall(Some(pended), arg1, ARG2, 0), Ordering::SeqCst);
    CALLS_DURING_PEND.store(CALLS.load(Ordering::SeqCst), Ordering::SeqCst);
    vTaskDelay(2);
    vTaskEndScheduler();
}

#[test]
fn pended_function_runs_once_on_timer_service_task_with_given_parameters() {
    let _guard = test_lock();
    CALLS.store(0, Ordering::SeqCst);
    RAN_ON.store(core::ptr::null_mut(), Ordering::SeqCst);
    set_preemption(true);
    let code = xTaskCreate(
        Some(caller),
        c"caller".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();

    assert_eq!(PEND_CODE.load(Ordering::SeqCst), pdPASS);
    assert_eq!(CALLS.load(Ordering::SeqCst), 1, "pended function ran once");
    let service = SERVICE.load(Ordering::SeqCst);
    let ran_on = RAN_ON.load(Ordering::SeqCst);
    assert!(!service.is_null());
    assert_eq!(ran_on, service, "ran on the timer service task");
    assert_ne!(ran_on, CALLER.load(Ordering::SeqCst), "did not run on the caller");
    assert_eq!(
        GOT_ARG1.load(Ordering::SeqCst),
        &ARG1_TARGET as *const u32 as *mut c_void
    );
    assert_eq!(GOT_ARG2.load(Ordering::SeqCst), ARG2);
}
