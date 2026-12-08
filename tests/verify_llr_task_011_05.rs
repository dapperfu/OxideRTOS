//! Host verification for LLR-TASK-011-05, written from the requirement text and STD-TASK-011-05.
//!
//! @relation(LLR-TASK-011-05)
//!
//! LLR-TASK-011-05: The OxideRTOS CSCI shall return the number of tasks from uxTaskGetNumberOfTasks with
//! the meaning the FreeRTOS Kernel V11.3.3 reference gives that name.
//!
//! The reference count is every task the kernel holds, which after start includes the idle task and,
//! with configUSE_TIMERS equal to 1, the timer service task.

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static IN_TASK: AtomicU32 = AtomicU32::new(0);
static AFTER_CREATE: AtomicU32 = AtomicU32::new(0);

extern "C" fn quiet(_arg: *mut c_void) {
    vTaskDelay(portMAX_DELAY);
}

extern "C" fn counter(_arg: *mut c_void) {
    IN_TASK.store(uxTaskGetNumberOfTasks(), SeqCst);
    let _ = xTaskCreate(
        Some(quiet),
        c"extra".as_ptr(),
        512,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    AFTER_CREATE.store(uxTaskGetNumberOfTasks(), SeqCst);
    vTaskEndScheduler();
}

#[test]
fn count_rises_by_one_per_creation_and_includes_the_idle_task() {
    let _guard = test_lock();
    assert_eq!(uxTaskGetNumberOfTasks(), 0);
    assert_eq!(
        xTaskCreate(
            Some(quiet),
            c"one".as_ptr(),
            512,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    assert_eq!(uxTaskGetNumberOfTasks(), 1);
    assert_eq!(
        xTaskCreate(
            Some(counter),
            c"two".as_ptr(),
            1024,
            core::ptr::null_mut(),
            2,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    assert_eq!(uxTaskGetNumberOfTasks(), 2);
    vTaskStartScheduler();
    let system_tasks = 1 + u32::from(configUSE_TIMERS == 1);
    assert_eq!(IN_TASK.load(SeqCst), 2 + system_tasks);
    assert_eq!(AFTER_CREATE.load(SeqCst), IN_TASK.load(SeqCst) + 1);
}
