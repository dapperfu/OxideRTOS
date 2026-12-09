//! Host checks written from the text of SRS-TIME-008.
//!
//! @relation(SRS-TIME-008)

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, portMAX_DELAY, set_preemption, test_lock, uxTaskPriorityGet, vTaskDelay, vTaskEndScheduler,
    vTaskStartScheduler, xPortSysTickHandler, xSemaphoreCreateMutex, xSemaphoreGive, xSemaphoreTake, xTaskCreate,
    SemaphoreHandle_t,
};

static ORDER: AtomicU32 = AtomicU32::new(0);
static HELD_PRIO: AtomicU32 = AtomicU32::new(0);
static AFTER_GIVE_PRIO: AtomicU32 = AtomicU32::new(0);
static MUTEX: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

fn note(step: u32) {
    let order = ORDER.load(Ordering::SeqCst);
    ORDER.store(order * 10 + step, Ordering::SeqCst);
}

fn mutex() -> SemaphoreHandle_t {
    MUTEX.load(Ordering::SeqCst) as SemaphoreHandle_t
}

fn create(entry: extern "C" fn(*mut c_void), priority: u32) {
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

fn setup() {
    set_preemption(true);
    ORDER.store(0, Ordering::SeqCst);
    MUTEX.store(xSemaphoreCreateMutex(), Ordering::SeqCst);
}

// STD-TIME-008: low holds the mutex, medium is ready, high takes the mutex.

extern "C" fn high_takes(_arg: *mut c_void) {
    vTaskDelay(1);
    let _ = xSemaphoreTake(mutex(), portMAX_DELAY);
    note(3);
    vTaskEndScheduler();
}

extern "C" fn medium_ready(_arg: *mut c_void) {
    vTaskDelay(1);
    note(9);
    vTaskEndScheduler();
}

extern "C" fn low_holds(_arg: *mut c_void) {
    let _ = xSemaphoreTake(mutex(), portMAX_DELAY);
    // Tick 1 readies the high and medium tasks. The high task then waits on the mutex.
    xPortSysTickHandler();
    note(1);
    HELD_PRIO.store(uxTaskPriorityGet(core::ptr::null_mut()), Ordering::SeqCst);
    let _ = xSemaphoreGive(mutex());
    AFTER_GIVE_PRIO.store(uxTaskPriorityGet(core::ptr::null_mut()), Ordering::SeqCst);
    note(2);
    vTaskEndScheduler();
}

#[test]
fn holder_runs_at_the_waiter_priority_until_it_gives_the_mutex() {
    let _guard = test_lock();
    setup();
    create(low_holds, 1);
    create(medium_ready, 2);
    create(high_takes, 3);
    vTaskStartScheduler();
    // The medium task does not run while the high task waits. The high task runs at the give.
    assert_eq!(ORDER.load(Ordering::SeqCst), 13);
    assert_eq!(HELD_PRIO.load(Ordering::SeqCst), 3);
}

extern "C" fn low_holds_alone(_arg: *mut c_void) {
    let _ = xSemaphoreTake(mutex(), portMAX_DELAY);
    xPortSysTickHandler();
    HELD_PRIO.store(uxTaskPriorityGet(core::ptr::null_mut()), Ordering::SeqCst);
    let _ = xSemaphoreGive(mutex());
    note(1);
    AFTER_GIVE_PRIO.store(uxTaskPriorityGet(core::ptr::null_mut()), Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn high_takes_and_waits(_arg: *mut c_void) {
    vTaskDelay(1);
    let _ = xSemaphoreTake(mutex(), portMAX_DELAY);
    let _ = xSemaphoreGive(mutex());
    vTaskDelay(portMAX_DELAY);
}

#[test]
fn holder_returns_to_its_base_priority_at_the_give() {
    let _guard = test_lock();
    setup();
    AFTER_GIVE_PRIO.store(99, Ordering::SeqCst);
    create(low_holds_alone, 1);
    create(high_takes_and_waits, 3);
    vTaskStartScheduler();
    assert_eq!(HELD_PRIO.load(Ordering::SeqCst), 3);
    assert_eq!(AFTER_GIVE_PRIO.load(Ordering::SeqCst), 1);
}

// A waiter that times out is no longer a waiter. The reference lowers the holder to its highest remaining waiter.

extern "C" fn high_times_out(_arg: *mut c_void) {
    vTaskDelay(1);
    let _ = xSemaphoreTake(mutex(), 2);
    vTaskDelay(portMAX_DELAY);
}

extern "C" fn medium_after_timeout(_arg: *mut c_void) {
    vTaskDelay(3);
    note(2);
    vTaskDelay(portMAX_DELAY);
}

extern "C" fn low_outlives_the_wait(_arg: *mut c_void) {
    let _ = xSemaphoreTake(mutex(), portMAX_DELAY);
    for _ in 0..3 {
        xPortSysTickHandler();
    }
    note(1);
    HELD_PRIO.store(uxTaskPriorityGet(core::ptr::null_mut()), Ordering::SeqCst);
    let _ = xSemaphoreGive(mutex());
    vTaskEndScheduler();
}

#[test]
fn holder_drops_the_inherited_priority_when_the_only_waiter_times_out() {
    let _guard = test_lock();
    setup();
    create(low_outlives_the_wait, 1);
    create(medium_after_timeout, 2);
    create(high_times_out, 3);
    vTaskStartScheduler();
    // After the timeout at tick 3 the medium task runs before the holder continues.
    assert_eq!(ORDER.load(Ordering::SeqCst), 21);
    assert_eq!(HELD_PRIO.load(Ordering::SeqCst), 1);
}
