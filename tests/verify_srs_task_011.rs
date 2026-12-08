//! Host verification for SRS-TASK-011, written from the requirement text and STD-TASK-011-01 through
//! STD-TASK-011-05.
//!
//! @relation(SRS-TASK-011)
//!
//! SRS-TASK-011: The OxideRTOS CSCI shall provide uxTaskGetStackHighWaterMark, pcTaskGetName,
//! xTaskGetCurrentTaskHandle, xTaskGetHandle, and uxTaskGetNumberOfTasks with the meanings the FreeRTOS
//! Kernel V11.3.3 reference gives those names.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

const DEPTH: u32 = 1024;

static ARM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static QUERIER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static CURRENT: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static BY_NAME: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::dangling_mut());
static MISSING: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::dangling_mut());
static MARK: AtomicU32 = AtomicU32::new(0);
static COUNT: AtomicU32 = AtomicU32::new(0);
static COUNT_AFTER: AtomicU32 = AtomicU32::new(0);
static NAME_OK: AtomicU32 = AtomicU32::new(0);
static OWN_NAME_OK: AtomicU32 = AtomicU32::new(0);

extern "C" fn quiet(_arg: *mut c_void) {
    vTaskDelay(portMAX_DELAY);
}

extern "C" fn querier(_arg: *mut c_void) {
    CURRENT.store(xTaskGetCurrentTaskHandle(), SeqCst);
    MARK.store(uxTaskGetStackHighWaterMark(core::ptr::null_mut()), SeqCst);
    let arm = ARM.load(SeqCst);
    if unsafe { CStr::from_ptr(pcTaskGetName(arm)) } == c"arm" {
        NAME_OK.store(1, SeqCst);
    }
    if unsafe { CStr::from_ptr(pcTaskGetName(core::ptr::null_mut())) } == c"querier" {
        OWN_NAME_OK.store(1, SeqCst);
    }
    BY_NAME.store(xTaskGetHandle(c"arm".as_ptr()), SeqCst);
    MISSING.store(xTaskGetHandle(c"missing".as_ptr()), SeqCst);
    COUNT.store(uxTaskGetNumberOfTasks(), SeqCst);
    let _ = xTaskCreate(
        Some(quiet),
        c"extra".as_ptr(),
        256,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    COUNT_AFTER.store(uxTaskGetNumberOfTasks(), SeqCst);
    vTaskEndScheduler();
}

#[test]
fn the_five_task_queries_return_their_reference_meanings() {
    let _guard = test_lock();
    let mut arm: TaskHandle_t = core::ptr::null_mut();
    let mut me: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(Some(quiet), c"arm".as_ptr(), 256, core::ptr::null_mut(), 1, &mut arm),
        pdPASS
    );
    assert_eq!(
        xTaskCreate(
            Some(querier),
            c"querier".as_ptr(),
            DEPTH,
            core::ptr::null_mut(),
            2,
            &mut me
        ),
        pdPASS
    );
    ARM.store(arm, SeqCst);
    QUERIER.store(me, SeqCst);
    vTaskStartScheduler();
    let mark = MARK.load(SeqCst);
    assert!(mark > 0 && mark < DEPTH, "high-water mark {mark} outside 1..{DEPTH}");
    assert_eq!(NAME_OK.load(SeqCst), 1);
    assert_eq!(OWN_NAME_OK.load(SeqCst), 1);
    assert_eq!(CURRENT.load(SeqCst), me);
    assert_eq!(BY_NAME.load(SeqCst), arm);
    assert!(MISSING.load(SeqCst).is_null());
    let system_tasks = 1 + u32::from(configUSE_TIMERS == 1);
    assert_eq!(COUNT.load(SeqCst), 2 + system_tasks);
    assert_eq!(COUNT_AFTER.load(SeqCst), COUNT.load(SeqCst) + 1);
}
