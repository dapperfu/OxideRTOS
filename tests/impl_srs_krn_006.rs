//! Host checks written from the text of SRS-KRN-006.
//!
//! @relation(SRS-KRN-006)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{
    configCHECK_FOR_STACK_OVERFLOW, configMAX_PRIORITIES, configUSE_IDLE_HOOK, configUSE_MALLOC_FAILED_HOOK,
    configUSE_TICK_HOOK, pdPASS, pvPortMalloc, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler,
    xTaskCreate, xTaskCreateStatic, xTaskGetTickCount, StackType_t, StaticTask_t, ASSERT_HITS, IDLE_HITS,
    MALLOC_FAIL_HITS, OVERFLOW_HITS, TICK_HITS,
};

static IDLE_DELTA: AtomicU32 = AtomicU32::new(0);
static TICK_DELTA: AtomicU32 = AtomicU32::new(0);
static TICKS: AtomicU32 = AtomicU32::new(0);

fn hits(counter: &AtomicU32) -> u32 {
    counter.load(Ordering::SeqCst)
}

extern "C" fn sleeper(_arg: *mut c_void) {
    let idle = hits(&IDLE_HITS);
    let tick_hits = hits(&TICK_HITS);
    let tick = xTaskGetTickCount();
    vTaskDelay(5);
    IDLE_DELTA.store(hits(&IDLE_HITS) - idle, Ordering::SeqCst);
    TICK_DELTA.store(hits(&TICK_HITS) - tick_hits, Ordering::SeqCst);
    TICKS.store(xTaskGetTickCount() - tick, Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn idle_hook_runs_while_no_task_is_ready_and_tick_hook_runs_once_per_tick() {
    let _guard = test_lock();
    assert_eq!(configUSE_IDLE_HOOK, 1);
    assert_eq!(configUSE_TICK_HOOK, 1);
    let code = xTaskCreate(
        Some(sleeper),
        c"sl".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert!(IDLE_DELTA.load(Ordering::SeqCst) > 0);
    assert_eq!(TICKS.load(Ordering::SeqCst), 5);
    assert_eq!(TICK_DELTA.load(Ordering::SeqCst), 5);
}

#[test]
fn malloc_failed_hook_runs_on_the_failing_allocation_only() {
    let _guard = test_lock();
    assert_eq!(configUSE_MALLOC_FAILED_HOOK, 1);
    let before = hits(&MALLOC_FAIL_HITS);
    assert!(!pvPortMalloc(16).is_null());
    assert_eq!(hits(&MALLOC_FAIL_HITS), before);
    assert!(pvPortMalloc(usize::MAX / 2).is_null());
    assert_eq!(hits(&MALLOC_FAIL_HITS), before + 1);
}

extern "C" fn parked(_arg: *mut c_void) {}

#[test]
fn assertion_hook_runs_for_a_failed_check() {
    let _guard = test_lock();
    let before = hits(&ASSERT_HITS);
    let code = xTaskCreate(
        Some(parked),
        c"p".as_ptr(),
        256,
        core::ptr::null_mut(),
        configMAX_PRIORITIES as u32,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    assert_eq!(hits(&ASSERT_HITS), before + 1);
}

const WORDS: usize = 2048;
static mut STACK: [StackType_t; WORDS] = [0; WORDS];
static OVERFLOW_BEFORE: AtomicU32 = AtomicU32::new(0);

extern "C" fn overflows(_arg: *mut c_void) {
    OVERFLOW_BEFORE.store(hits(&OVERFLOW_HITS), Ordering::SeqCst);
    // Write over the painted end of this task's own stack, as an overflow does.
    unsafe {
        let base = (&raw mut STACK).cast::<u8>();
        for index in 0..16 {
            base.add(index).write_volatile(0);
        }
    }
    vTaskDelay(1);
    vTaskEndScheduler();
}

#[test]
fn stack_overflow_hook_runs_after_the_painted_stack_end_is_overwritten() {
    let _guard = test_lock();
    assert_eq!(configCHECK_FOR_STACK_OVERFLOW, 2);
    let mut tcb = StaticTask_t { bytes: [0; 768] };
    let before = hits(&OVERFLOW_HITS);
    let handle = xTaskCreateStatic(
        Some(overflows),
        c"ovf".as_ptr(),
        WORDS as u32,
        core::ptr::null_mut(),
        1,
        (&raw mut STACK).cast(),
        &mut tcb,
    );
    assert!(!handle.is_null());
    vTaskStartScheduler();
    assert_eq!(OVERFLOW_BEFORE.load(Ordering::SeqCst), before);
    assert!(hits(&OVERFLOW_HITS) > before);
}
