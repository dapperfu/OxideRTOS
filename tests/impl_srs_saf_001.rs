//! Host checks written from the text of SRS-SAF-001.
//!
//! @relation(SRS-SAF-001)
//!
//! The analysis part of the qualification method is not covered by a host test.

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, portMAX_DELAY, set_preemption, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler,
    xPortSysTickHandler, xSemaphoreCreateMutex, xSemaphoreGive, xSemaphoreTake, xTaskCreate, xTaskGetTickCount,
    SemaphoreHandle_t,
};

static ORDER: AtomicU32 = AtomicU32::new(0);
static MEDIUM_TICKS: AtomicU32 = AtomicU32::new(0);
static MUTEX: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

fn note(step: u32) {
    let order = ORDER.load(Ordering::SeqCst);
    ORDER.store(order * 10 + step, Ordering::SeqCst);
}

fn mutex() -> SemaphoreHandle_t {
    MUTEX.load(Ordering::SeqCst) as SemaphoreHandle_t
}

extern "C" fn high(_arg: *mut c_void) {
    vTaskDelay(1);
    let _ = xSemaphoreTake(mutex(), portMAX_DELAY);
    note(3);
    vTaskEndScheduler();
}

/// A medium task that never blocks once ready. Without inheritance it would starve the holder and the waiter.
extern "C" fn medium(_arg: *mut c_void) {
    vTaskDelay(1);
    loop {
        MEDIUM_TICKS.fetch_add(1, Ordering::SeqCst);
        note(9);
        xPortSysTickHandler();
    }
}

extern "C" fn low(_arg: *mut c_void) {
    let _ = xSemaphoreTake(mutex(), portMAX_DELAY);
    let start = xTaskGetTickCount();
    // The holder works for three ticks while the high task waits.
    while xTaskGetTickCount().wrapping_sub(start) < 3 {
        xPortSysTickHandler();
    }
    note(1);
    let _ = xSemaphoreGive(mutex());
    note(2);
    vTaskEndScheduler();
}

#[test]
fn medium_task_does_not_run_while_the_high_task_waits_on_the_mutex() {
    let _guard = test_lock();
    set_preemption(true);
    ORDER.store(0, Ordering::SeqCst);
    MEDIUM_TICKS.store(0, Ordering::SeqCst);
    MUTEX.store(xSemaphoreCreateMutex(), Ordering::SeqCst);
    for (entry, priority) in [(low as extern "C" fn(*mut c_void), 1), (medium, 2), (high, 3)] {
        let code = xTaskCreate(
            Some(entry),
            c"t".as_ptr(),
            2048,
            core::ptr::null_mut(),
            priority,
            core::ptr::null_mut(),
        );
        assert_eq!(code, pdPASS);
    }
    vTaskStartScheduler();
    // The holder finishes and gives, the high task runs at the give, and the medium task never ran.
    assert_eq!(ORDER.load(Ordering::SeqCst), 13);
    assert_eq!(MEDIUM_TICKS.load(Ordering::SeqCst), 0);
}
