//! Host verification for SRS-KRN-005, written from the requirement text and STD-KRN-005.
//!
//! @relation(SRS-KRN-005)
//!
//! SRS-KRN-005: When configUSE_TIMERS equals 1, the OxideRTOS CSCI shall create the timer service task
//! when the scheduler starts.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

extern "C" {
    fn vApplicationGetTimerTaskMemory(tcb: *mut *mut StaticTask_t, stack: *mut *mut StackType_t, words: *mut u32);
}

static CALLBACK_TASK: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static CALLS: AtomicU32 = AtomicU32::new(0);
static COUNT: AtomicU32 = AtomicU32::new(0);
static IDLE: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

fn spawn(entry: extern "C" fn(*mut c_void), label: &CStr, priority: u32) -> TaskHandle_t {
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(
            Some(entry),
            label.as_ptr(),
            1024,
            core::ptr::null_mut(),
            priority,
            &mut handle
        ),
        pdPASS
    );
    handle
}

extern "C" fn callback(_timer: TimerHandle_t) {
    CALLS.fetch_add(1, SeqCst);
    CALLBACK_TASK.store(xTaskGetCurrentTaskHandle(), SeqCst);
}

extern "C" fn watcher(_arg: *mut c_void) {
    COUNT.store(uxTaskGetNumberOfTasks(), SeqCst);
    IDLE.store(xTaskGetIdleTaskHandle(), SeqCst);
    vTaskDelay(5);
    vTaskEndScheduler();
}

#[test]
fn timer_callbacks_run_on_a_task_created_at_start() {
    let _guard = test_lock();
    CALLS.store(0, SeqCst);
    CALLBACK_TASK.store(core::ptr::null_mut(), SeqCst);
    assert_eq!(configUSE_TIMERS, 1);
    let timer = xTimerCreate(c"once".as_ptr(), 2, pdFALSE, core::ptr::null_mut(), Some(callback));
    assert!(!timer.is_null());
    assert_eq!(xTimerStart(timer, 0), pdPASS);
    let app = spawn(watcher, c"watch", 1);
    assert_eq!(uxTaskGetNumberOfTasks(), 1);
    vTaskStartScheduler();
    assert_eq!(CALLS.load(SeqCst), 1);
    let service = CALLBACK_TASK.load(SeqCst);
    assert!(!service.is_null());
    assert_ne!(service, app);
    assert_ne!(service, IDLE.load(SeqCst));
    // After start the kernel holds the application task, the idle task, and the timer service task.
    assert_eq!(COUNT.load(SeqCst), 3);
    let mut tcb: *mut StaticTask_t = core::ptr::null_mut();
    let mut stack: *mut StackType_t = core::ptr::null_mut();
    let mut words = 0u32;
    unsafe { vApplicationGetTimerTaskMemory(&mut tcb, &mut stack, &mut words) };
    assert_eq!(service, tcb.cast::<c_void>());
}
