//! Host verification for SRS-TMR-002, written from the requirement text and STD-TMR-002.
//!
//! @relation(SRS-TMR-002)
//!
//! SRS-TMR-002: The OxideRTOS CSCI shall create a one-shot or auto-reload timer with xTimerCreate and
//! xTimerCreateStatic, as selected by the auto-reload argument in the FreeRTOS Kernel V11.3.3 reference.

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{
    pdFALSE, pdPASS, pdTRUE, pvPortMalloc, set_preemption, test_lock, vPortFree, vTaskDelay, vTaskEndScheduler,
    vTaskStartScheduler, xPortGetFreeHeapSize, xTaskCreate, xTimerCreate, xTimerCreateStatic, xTimerStart,
    StaticTimer_t, TimerHandle_t, MALLOC_FAIL_HITS,
};

static AUTO_DYN: AtomicU32 = AtomicU32::new(0);
static ONCE_DYN: AtomicU32 = AtomicU32::new(0);
static AUTO_STAT: AtomicU32 = AtomicU32::new(0);
static ONCE_STAT: AtomicU32 = AtomicU32::new(0);

extern "C" fn cb_auto_dyn(_t: TimerHandle_t) {
    AUTO_DYN.fetch_add(1, Ordering::SeqCst);
}
extern "C" fn cb_once_dyn(_t: TimerHandle_t) {
    ONCE_DYN.fetch_add(1, Ordering::SeqCst);
}
extern "C" fn cb_auto_stat(_t: TimerHandle_t) {
    AUTO_STAT.fetch_add(1, Ordering::SeqCst);
}
extern "C" fn cb_once_stat(_t: TimerHandle_t) {
    ONCE_STAT.fetch_add(1, Ordering::SeqCst);
}

extern "C" fn window(_arg: *mut c_void) {
    // Period 3: ticks 3, 6, 9 fall inside a 10-tick window.
    vTaskDelay(10);
    vTaskEndScheduler();
}

fn zeroed_static() -> Box<StaticTimer_t> {
    Box::new(StaticTimer_t { bytes: [0; 256] })
}

#[test]
fn four_timers_are_created_and_static_creation_uses_no_heap() {
    let _guard = test_lock();
    let hooks_before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    let mut auto_storage = zeroed_static();
    let mut once_storage = zeroed_static();

    let auto_dyn = xTimerCreate(c"auto-d".as_ptr(), 3, pdTRUE, core::ptr::null_mut(), Some(cb_auto_dyn));
    let once_dyn = xTimerCreate(c"once-d".as_ptr(), 3, pdFALSE, core::ptr::null_mut(), Some(cb_once_dyn));
    let heap_before_static = xPortGetFreeHeapSize();
    let auto_stat = xTimerCreateStatic(
        c"auto-s".as_ptr(),
        3,
        pdTRUE,
        core::ptr::null_mut(),
        Some(cb_auto_stat),
        &mut *auto_storage,
    );
    let once_stat = xTimerCreateStatic(
        c"once-s".as_ptr(),
        3,
        pdFALSE,
        core::ptr::null_mut(),
        Some(cb_once_stat),
        &mut *once_storage,
    );
    let heap_after_static = xPortGetFreeHeapSize();

    assert!(!auto_dyn.is_null());
    assert!(!once_dyn.is_null());
    assert!(!auto_stat.is_null());
    assert!(!once_stat.is_null());
    assert_eq!(
        heap_before_static, heap_after_static,
        "static creation does not use the heap"
    );
    assert_eq!(
        MALLOC_FAIL_HITS.load(Ordering::SeqCst),
        hooks_before,
        "no malloc-failed hook"
    );
}

#[test]
fn auto_reload_argument_selects_repeating_or_single_expiry() {
    let _guard = test_lock();
    set_preemption(true);
    for counter in [&AUTO_DYN, &ONCE_DYN, &AUTO_STAT, &ONCE_STAT] {
        counter.store(0, Ordering::SeqCst);
    }
    let mut auto_storage = zeroed_static();
    let mut once_storage = zeroed_static();
    let timers = [
        xTimerCreate(c"auto-d".as_ptr(), 3, pdTRUE, core::ptr::null_mut(), Some(cb_auto_dyn)),
        xTimerCreate(c"once-d".as_ptr(), 3, pdFALSE, core::ptr::null_mut(), Some(cb_once_dyn)),
        xTimerCreateStatic(
            c"auto-s".as_ptr(),
            3,
            pdTRUE,
            core::ptr::null_mut(),
            Some(cb_auto_stat),
            &mut *auto_storage,
        ),
        xTimerCreateStatic(
            c"once-s".as_ptr(),
            3,
            pdFALSE,
            core::ptr::null_mut(),
            Some(cb_once_stat),
            &mut *once_storage,
        ),
    ];
    for timer in timers {
        assert!(!timer.is_null());
        assert_eq!(xTimerStart(timer, 0), pdPASS);
    }
    let code = xTaskCreate(
        Some(window),
        c"window".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();

    assert_eq!(AUTO_DYN.load(Ordering::SeqCst), 3, "dynamic auto-reload repeats");
    assert_eq!(ONCE_DYN.load(Ordering::SeqCst), 1, "dynamic one-shot expires once");
    assert_eq!(AUTO_STAT.load(Ordering::SeqCst), 3, "static auto-reload repeats");
    assert_eq!(ONCE_STAT.load(Ordering::SeqCst), 1, "static one-shot expires once");
}

#[test]
fn failed_dynamic_creation_returns_null_handle() {
    let _guard = test_lock();
    // Exhaust the heap so that the timer record cannot be allocated.
    let mut held = Vec::new();
    let mut chunk = 4096usize;
    while chunk > 0 {
        let block = pvPortMalloc(chunk);
        if block.is_null() {
            chunk /= 2;
        } else {
            held.push(block);
        }
    }
    let hooks_before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    let timer = xTimerCreate(c"none".as_ptr(), 3, pdTRUE, core::ptr::null_mut(), Some(cb_auto_dyn));
    assert!(timer.is_null(), "failed creation returns a null handle");
    assert!(
        MALLOC_FAIL_HITS.load(Ordering::SeqCst) > hooks_before,
        "malloc-failed hook ran"
    );
    for block in held {
        vPortFree(block);
    }
}
