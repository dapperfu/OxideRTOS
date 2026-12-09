//! Host checks written from the text of SRS-TIME-001.
//!
//! @relation(SRS-TIME-001)

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, portMAX_DELAY, set_preemption, test_lock, vPortSimulateInterruptEnter, vPortSimulateInterruptExit,
    vTaskEndScheduler, vTaskStartScheduler, xSemaphoreCreateBinary, xSemaphoreGive, xSemaphoreGiveFromISR,
    xSemaphoreTake, xTaskCreate, SemaphoreHandle_t,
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

extern "C" fn high(_arg: *mut c_void) {
    note(1);
    let _ = xSemaphoreTake(sem(), portMAX_DELAY);
    note(3);
    vTaskEndScheduler();
}

extern "C" fn low_gives(_arg: *mut c_void) {
    note(2);
    let _ = xSemaphoreGive(sem());
    note(4);
    vTaskEndScheduler();
}

extern "C" fn low_interrupted(_arg: *mut c_void) {
    note(2);
    vPortSimulateInterruptEnter();
    let _ = xSemaphoreGiveFromISR(sem(), core::ptr::null_mut());
    vPortSimulateInterruptExit();
    note(4);
    vTaskEndScheduler();
}

fn run(low: extern "C" fn(*mut c_void)) -> u32 {
    set_preemption(true);
    ORDER.store(0, Ordering::SeqCst);
    SEM.store(xSemaphoreCreateBinary(), Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(low),
            c"lo".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    assert_eq!(
        xTaskCreate(
            Some(high),
            c"hi".as_ptr(),
            2048,
            core::ptr::null_mut(),
            3,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    ORDER.load(Ordering::SeqCst)
}

#[test]
fn highest_ready_task_runs_first_and_preempts_a_task_give() {
    let _guard = test_lock();
    // The higher task runs first although it was created second, blocks, and preempts the giver at the give.
    assert_eq!(run(low_gives), 123);
}

#[test]
fn higher_task_readied_from_an_interrupt_preempts_at_the_interrupt_exit() {
    let _guard = test_lock();
    assert_eq!(run(low_interrupted), 123);
}
