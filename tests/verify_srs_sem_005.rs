//! Host verification for SRS-SEM-005, written from the requirement text and STD-SEM-005.
//!
//! @relation(SRS-SEM-005)
//!
//! Requirement: The OxideRTOS CSCI shall accept a give of a mutex only from the task that holds it
//! and not from an interrupt.
//!
//! Expected results: the owner give returns pdPASS; another task cannot give the mutex;
//! xSemaphoreGiveFromISR on the mutex runs the assertion hook; xSemaphoreGiveFromISR on a binary
//! semaphore wakes a waiter and does not block (STD-SEM-005). A rejected give leaves the mutex held
//! by its owner.
#![allow(dead_code)]

use core::ffi::c_void;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicI64, Ordering::SeqCst};
use oxide_rtos::*;

static R: [AtomicI64; 32] = [const { AtomicI64::new(0) }; 32];

fn rec(slot: usize, value: i64) {
    R[slot].store(value, SeqCst);
}

fn got(slot: usize) -> i64 {
    R[slot].load(SeqCst)
}

fn clear() {
    for slot in &R {
        slot.store(-99, SeqCst);
    }
}

fn start(entry: extern "C" fn(*mut c_void), priority: UBaseType_t) {
    let code = xTaskCreate(Some(entry), c"verify".as_ptr(), 4096, null_mut(), priority, null_mut());
    assert_eq!(code, pdPASS);
}

fn send(queue: QueueHandle_t, value: u32, wait: TickType_t) -> i64 {
    xQueueSend(queue, &value as *const u32 as *const c_void, wait) as i64
}

fn receive(queue: QueueHandle_t, wait: TickType_t) -> (i64, i64) {
    let mut out = 0xDEAD_BEEFu32;
    let code = xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, wait) as i64;
    (code, out as i64)
}

fn peek(queue: QueueHandle_t, wait: TickType_t) -> (i64, i64) {
    let mut out = 0xDEAD_BEEFu32;
    let code = xQueuePeek(queue, &mut out as *mut u32 as *mut c_void, wait) as i64;
    (code, out as i64)
}

fn run(entry: extern "C" fn(*mut c_void)) {
    clear();
    start(entry, 1);
    vTaskStartScheduler();
}

use core::sync::atomic::AtomicPtr;

static MUTEX: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static SEM: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

extern "C" fn other_task(_arg: *mut c_void) {
    let mutex = MUTEX.load(SeqCst) as SemaphoreHandle_t;
    rec(10, xSemaphoreGive(mutex) as i64);
    rec(11, xSemaphoreTake(mutex, 0) as i64);
}

extern "C" fn owner(_arg: *mut c_void) {
    let mutex = xSemaphoreCreateMutex();
    MUTEX.store(mutex, SeqCst);
    rec(0, xSemaphoreTake(mutex, 0) as i64);
    start(other_task, 2);
    vTaskDelay(1);
    // From an interrupt: rejected, and the mutex stays held.
    let asserts = ASSERT_HITS.load(SeqCst) as i64;
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    let code = xSemaphoreGiveFromISR(mutex, &mut woken);
    vPortSimulateInterruptExit();
    rec(1, ASSERT_HITS.load(SeqCst) as i64 - asserts);
    rec(2, code as i64);
    rec(3, xSemaphoreGive(mutex) as i64);
    vTaskEndScheduler();
}

extern "C" fn waiter(_arg: *mut c_void) {
    let sem = SEM.load(SeqCst) as SemaphoreHandle_t;
    rec(10, 1);
    rec(11, xSemaphoreTake(sem, portMAX_DELAY) as i64);
}

extern "C" fn interrupter(_arg: *mut c_void) {
    let sem = xSemaphoreCreateBinary();
    SEM.store(sem, SeqCst);
    rec(10, 0);
    rec(11, -1);
    start(waiter, 2);
    rec(0, got(10));
    rec(1, got(11));
    let mut woken: BaseType_t = pdFALSE;
    let before = xTaskGetTickCount();
    vPortSimulateInterruptEnter();
    let code = xSemaphoreGiveFromISR(sem, &mut woken);
    vPortSimulateInterruptExit();
    rec(2, code as i64);
    rec(3, xTaskGetTickCount().wrapping_sub(before) as i64);
    rec(4, woken as i64);
    vTaskDelay(1);
    rec(5, got(11));
    vTaskEndScheduler();
}

#[test]
fn only_the_owner_gives_the_mutex() {
    let _guard = test_lock();
    set_asserts(true);
    run(owner);
    assert_eq!(got(0), pdPASS as i64, "owner could not take the mutex");
    assert_eq!(got(10), pdFAIL as i64, "STD-SEM-005: another task gave the mutex");
    assert_eq!(
        got(11),
        pdFAIL as i64,
        "the mutex was released by the other task's give"
    );
    assert!(
        got(1) >= 1,
        "STD-SEM-005: xSemaphoreGiveFromISR on a mutex did not reach the assertion hook"
    );
    assert_ne!(got(2), pdPASS as i64, "xSemaphoreGiveFromISR on a mutex was accepted");
    assert_eq!(got(3), pdPASS as i64, "STD-SEM-005: owner give did not return pdPASS");
}

#[test]
fn interrupt_give_of_a_binary_semaphore_wakes_a_waiter() {
    let _guard = test_lock();
    run(interrupter);
    assert_eq!(got(0), 1, "waiter did not run");
    assert_eq!(got(1), -1, "waiter did not block");
    assert_eq!(
        got(2),
        pdPASS as i64,
        "xSemaphoreGiveFromISR on a binary semaphore failed"
    );
    assert_eq!(got(3), 0, "xSemaphoreGiveFromISR blocked");
    assert_eq!(
        got(4),
        pdTRUE as i64,
        "a higher-priority waiter was not reported as woken"
    );
    assert_eq!(got(5), pdPASS as i64, "STD-SEM-005: the waiter was not woken");
}
