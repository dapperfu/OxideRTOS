//! Host verification for SRS-TIME-001, written from the requirement text and STD-TIME-001.
//!
//! @relation(SRS-TIME-001)
//!
//! SRS-TIME-001: When configUSE_PREEMPTION equals 1, the OxideRTOS CSCI shall run the highest-priority
//! ready task, preempting a lower-priority running task when a higher-priority task becomes ready.
//!
//! The analyzer capture of STD-TIME-001 is replaced by an order log written by the tasks.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static SEM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

static LOG: [AtomicU32; 64] = [const { AtomicU32::new(0) }; 64];
static LEN: AtomicU32 = AtomicU32::new(0);

fn note(value: u32) {
    let index = LEN.fetch_add(1, SeqCst) as usize;
    if index < LOG.len() {
        LOG[index].store(value, SeqCst);
    }
}

fn notes() -> Vec<u32> {
    let count = (LEN.load(SeqCst) as usize).min(LOG.len());
    LOG[..count].iter().map(|slot| slot.load(SeqCst)).collect()
}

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

extern "C" fn high_on_semaphore(_arg: *mut c_void) {
    for round in 0..2 {
        let _ = xSemaphoreTake(SEM.load(SeqCst), portMAX_DELAY);
        note(100 + round);
    }
    vTaskEndScheduler();
}

extern "C" fn low_gives(_arg: *mut c_void) {
    for round in 0..2 {
        note(10 + round);
        let _ = xSemaphoreGive(SEM.load(SeqCst));
        note(20 + round);
    }
}

#[test]
fn a_give_that_readies_a_higher_task_preempts_the_giver() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    assert_eq!(configUSE_PREEMPTION, 1);
    SEM.store(xSemaphoreCreateBinary(), SeqCst);
    spawn(high_on_semaphore, c"high", 3);
    spawn(low_gives, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![10, 100, 20, 11, 101]);
}

extern "C" fn high_delays(_arg: *mut c_void) {
    vTaskDelay(3);
    note(xTaskGetTickCount());
    vTaskEndScheduler();
}

extern "C" fn low_spins(_arg: *mut c_void) {
    for _ in 0..10 {
        note(1000 + xTaskGetTickCount());
        xPortSysTickHandler();
    }
    note(9999);
}

#[test]
fn a_tick_that_readies_a_higher_task_preempts_at_that_tick() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    spawn(high_delays, c"high", 3);
    spawn(low_spins, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1000, 1001, 1002, 3]);
}

extern "C" fn highest_of_three(_arg: *mut c_void) {
    note(3);
}

extern "C" fn middle_of_three(_arg: *mut c_void) {
    note(2);
}

extern "C" fn lowest_of_three(_arg: *mut c_void) {
    note(1);
    vTaskEndScheduler();
}

#[test]
fn ready_tasks_run_in_priority_order() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    spawn(lowest_of_three, c"p1", 1);
    spawn(middle_of_three, c"p2", 2);
    spawn(highest_of_three, c"p3", 3);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![3, 2, 1]);
}

extern "C" fn high_from_isr(_arg: *mut c_void) {
    let _ = xSemaphoreTake(SEM.load(SeqCst), portMAX_DELAY);
    note(3);
    vTaskEndScheduler();
}

extern "C" fn low_interrupted(_arg: *mut c_void) {
    note(1);
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    let _ = xSemaphoreGiveFromISR(SEM.load(SeqCst), &mut woken);
    note(2);
    vPortSimulateInterruptExit();
    note(9);
}

#[test]
fn an_interrupt_that_readies_a_higher_task_preempts_on_return() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    SEM.store(xSemaphoreCreateBinary(), SeqCst);
    spawn(high_from_isr, c"high", 3);
    spawn(low_interrupted, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2, 3]);
}
