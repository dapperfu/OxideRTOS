//! Host verification for SRS-KRN-004, written from the requirement text and STD-KRN-004.
//!
//! @relation(SRS-KRN-004)
//!
//! SRS-KRN-004: The OxideRTOS CSCI shall create an idle task when the scheduler starts and run that idle
//! task only when no higher-priority application task is ready.
//!
//! The idle-hook pin of STD-KRN-004 is the idle-hook call count.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

extern "C" {
    fn vApplicationGetIdleTaskMemory(tcb: *mut *mut StaticTask_t, stack: *mut *mut StackType_t, words: *mut u32);
}

static IDLE: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static IDLE_PRIO: AtomicU32 = AtomicU32::new(u32::MAX);
static COUNT: AtomicU32 = AtomicU32::new(0);
static BUSY_HITS: AtomicU32 = AtomicU32::new(u32::MAX);
static IDLE_RUN_HITS: AtomicU32 = AtomicU32::new(0);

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

extern "C" fn spinner(_arg: *mut c_void) {
    IDLE.store(xTaskGetIdleTaskHandle(), SeqCst);
    IDLE_PRIO.store(uxTaskPriorityGet(xTaskGetIdleTaskHandle()), SeqCst);
    COUNT.store(uxTaskGetNumberOfTasks(), SeqCst);
    // A ready higher-priority task spins across ticks: the idle task must not run.
    let before = IDLE_HITS.load(SeqCst);
    for _ in 0..20 {
        xPortSysTickHandler();
    }
    BUSY_HITS.store(IDLE_HITS.load(SeqCst) - before, SeqCst);
    // Every application task blocks: the idle task runs.
    let before = IDLE_HITS.load(SeqCst);
    vTaskDelay(5);
    IDLE_RUN_HITS.store(IDLE_HITS.load(SeqCst) - before, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn idle_is_created_at_start_and_runs_only_when_nothing_higher_is_ready() {
    let _guard = test_lock();
    assert!(xTaskGetIdleTaskHandle().is_null());
    spawn(spinner, c"spin", 1);
    assert_eq!(uxTaskGetNumberOfTasks(), 1);
    vTaskStartScheduler();
    let idle = IDLE.load(SeqCst);
    assert!(!idle.is_null());
    assert_eq!(IDLE_PRIO.load(SeqCst), 0);
    let mut tcb: *mut StaticTask_t = core::ptr::null_mut();
    let mut stack: *mut StackType_t = core::ptr::null_mut();
    let mut words = 0u32;
    unsafe { vApplicationGetIdleTaskMemory(&mut tcb, &mut stack, &mut words) };
    // With static allocation the idle task lives in the memory the application provides.
    assert_eq!(idle, tcb.cast::<c_void>());
    let system_tasks = 1 + u32::from(configUSE_TIMERS == 1);
    assert_eq!(COUNT.load(SeqCst), 1 + system_tasks);
    assert_eq!(BUSY_HITS.load(SeqCst), 0);
    assert!(IDLE_RUN_HITS.load(SeqCst) >= 1);
}
