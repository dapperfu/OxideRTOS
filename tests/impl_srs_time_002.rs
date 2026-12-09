//! Host checks written from the text of SRS-TIME-002.
//!
//! @relation(SRS-TIME-002)

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, portMAX_DELAY, set_preemption, taskYIELD, test_lock, vTaskDelay, vTaskEndScheduler, vTaskPrioritySet,
    vTaskStartScheduler, xPortSysTickHandler, xSemaphoreCreateBinary, xSemaphoreGive, xSemaphoreTake, xTaskCreate,
    SemaphoreHandle_t,
};

static ORDER: AtomicU32 = AtomicU32::new(0);
static SEM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

fn note(step: u32) {
    let order = ORDER.load(Ordering::SeqCst);
    ORDER.store(order * 10 + step, Ordering::SeqCst);
}

fn sem() -> SemaphoreHandle_t {
    SEM.load(Ordering::SeqCst) as SemaphoreHandle_t
}

fn start(entry: extern "C" fn(*mut c_void), priority: u32) {
    set_preemption(false);
    ORDER.store(0, Ordering::SeqCst);
    SEM.store(xSemaphoreCreateBinary(), Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(entry),
            c"t".as_ptr(),
            2048,
            core::ptr::null_mut(),
            priority,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    set_preemption(true);
}

extern "C" fn ready_high(_arg: *mut c_void) {
    note(9);
    vTaskEndScheduler();
}

extern "C" fn spins_then_yields(_arg: *mut c_void) {
    assert_eq!(
        xTaskCreate(
            Some(ready_high),
            c"hi".as_ptr(),
            2048,
            core::ptr::null_mut(),
            2,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    for _ in 0..3 {
        xPortSysTickHandler();
        note(1);
    }
    taskYIELD();
    note(2);
    vTaskEndScheduler();
}

#[test]
fn ready_higher_task_waits_across_ticks_until_the_yield() {
    let _guard = test_lock();
    start(spins_then_yields, 1);
    assert_eq!(ORDER.load(Ordering::SeqCst), 1119);
}

extern "C" fn waiting_high(_arg: *mut c_void) {
    let _ = xSemaphoreTake(sem(), portMAX_DELAY);
    note(9);
    vTaskEndScheduler();
}

extern "C" fn gives_then_blocks(_arg: *mut c_void) {
    assert_eq!(
        xTaskCreate(
            Some(waiting_high),
            c"hi".as_ptr(),
            2048,
            core::ptr::null_mut(),
            2,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    taskYIELD();
    note(1);
    let _ = xSemaphoreGive(sem());
    note(2);
    vTaskDelay(1);
    note(3);
    vTaskEndScheduler();
}

#[test]
fn give_does_not_switch_and_the_block_does() {
    let _guard = test_lock();
    start(gives_then_blocks, 1);
    assert_eq!(ORDER.load(Ordering::SeqCst), 129);
}

extern "C" fn equal_low(_arg: *mut c_void) {
    note(9);
    vTaskEndScheduler();
}

extern "C" fn lowers_itself(_arg: *mut c_void) {
    assert_eq!(
        xTaskCreate(
            Some(equal_low),
            c"lo".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskPrioritySet(core::ptr::null_mut(), 0);
    note(1);
    taskYIELD();
    note(2);
    vTaskEndScheduler();
}

#[test]
fn lowering_the_caller_priority_does_not_switch_until_the_yield() {
    let _guard = test_lock();
    start(lowers_itself, 2);
    assert_eq!(ORDER.load(Ordering::SeqCst), 19);
}

extern "C" fn tick_sleeper(_arg: *mut c_void) {
    vTaskDelay(1);
    note(2);
    vTaskEndScheduler();
}

extern "C" fn tick_spinner(_arg: *mut c_void) {
    // The ticks end the higher task's delay, but without preemption it waits for the yield.
    for _ in 0..3 {
        xPortSysTickHandler();
    }
    note(1);
    taskYIELD();
    note(9);
    vTaskDelay(portMAX_DELAY);
}

#[test]
fn a_tick_wake_waits_for_the_cooperative_yield() {
    let _guard = test_lock();
    set_preemption(false);
    ORDER.store(0, Ordering::SeqCst);
    let none = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(Some(tick_sleeper), c"hs".as_ptr(), 2048, none, 3, core::ptr::null_mut()),
        pdPASS
    );
    assert_eq!(
        xTaskCreate(Some(tick_spinner), c"ls".as_ptr(), 2048, none, 1, core::ptr::null_mut()),
        pdPASS
    );
    vTaskStartScheduler();
    set_preemption(true);
    assert_eq!(ORDER.load(Ordering::SeqCst), 12);
}
