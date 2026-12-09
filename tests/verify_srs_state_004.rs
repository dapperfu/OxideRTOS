//! Host verification for SRS-STATE-004, written from the requirement text and STD-STATE-004.
//!
//! @relation(SRS-STATE-004)
//!
//! SRS-STATE-004: The OxideRTOS CSCI shall accept a kernel service whose FreeRTOS name ends in FromISR
//! only from Interrupt Context, without blocking inside that service, reporting through the
//! higher-priority-task-woken flag when the service readies a task of higher priority than the
//! interrupted task.
//!
//! The GPIO interrupt of STD-STATE-004 is the host simulated interrupt. STD-STATE-004 also expects a
//! non-FromISR give from an interrupt to assert; the SRS-STATE-004 text covers FromISR services only, so
//! that case is reported as a requirement and test-case discrepancy and is not checked here.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static LOG: [AtomicU32; 32] = [const { AtomicU32::new(0) }; 32];
static LEN: AtomicU32 = AtomicU32::new(0);
static SEM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static WOKEN: AtomicI32 = AtomicI32::new(-9);
static CODE: AtomicI32 = AtomicI32::new(-9);
static VALUES: [AtomicU32; 4] = [const { AtomicU32::new(u32::MAX) }; 4];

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

fn clear() {
    LEN.store(0, SeqCst);
    WOKEN.store(-9, SeqCst);
    CODE.store(-9, SeqCst);
    for slot in &VALUES {
        slot.store(u32::MAX, SeqCst);
    }
    SEM.store(xSemaphoreCreateBinary(), SeqCst);
}

fn spawn(entry: extern "C" fn(*mut c_void), label: &CStr, priority: u32) {
    assert_eq!(
        xTaskCreate(
            Some(entry),
            label.as_ptr(),
            1024,
            core::ptr::null_mut(),
            priority,
            core::ptr::null_mut()
        ),
        pdPASS
    );
}

extern "C" fn high_waiter(_arg: *mut c_void) {
    note(1);
    let _ = xSemaphoreTake(SEM.load(SeqCst), portMAX_DELAY);
    note(4);
    vTaskEndScheduler();
}

extern "C" fn interrupted(_arg: *mut c_void) {
    note(2);
    let mut woken: BaseType_t = pdFALSE;
    let tick = xTaskGetTickCount();
    vPortSimulateInterruptEnter();
    CODE.store(xSemaphoreGiveFromISR(SEM.load(SeqCst), &mut woken), SeqCst);
    WOKEN.store(woken, SeqCst);
    VALUES[0].store(xTaskGetTickCount() - tick, SeqCst);
    note(3);
    vPortSimulateInterruptExit();
    note(9);
}

#[test]
fn fromisr_give_does_not_block_and_reports_the_woken_flag() {
    let _guard = test_lock();
    clear();
    spawn(high_waiter, c"high", 3);
    spawn(interrupted, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(CODE.load(SeqCst), pdPASS);
    assert_eq!(WOKEN.load(SeqCst), pdTRUE);
    assert_eq!(VALUES[0].load(SeqCst), 0);
    // The higher-priority task runs after the interrupt returns, not inside it.
    assert_eq!(notes(), vec![1, 2, 3, 4]);
}

extern "C" fn low_waiter(_arg: *mut c_void) {
    let _ = xSemaphoreTake(SEM.load(SeqCst), portMAX_DELAY);
    note(5);
    vTaskEndScheduler();
}

extern "C" fn high_interrupted(_arg: *mut c_void) {
    vTaskDelay(1);
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    CODE.store(xSemaphoreGiveFromISR(SEM.load(SeqCst), &mut woken), SeqCst);
    WOKEN.store(woken, SeqCst);
    vPortSimulateInterruptExit();
    note(4);
    vTaskDelay(1);
}

#[test]
fn readying_a_lower_priority_task_leaves_the_woken_flag_clear() {
    let _guard = test_lock();
    clear();
    spawn(high_interrupted, c"high", 3);
    spawn(low_waiter, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(CODE.load(SeqCst), pdPASS);
    assert_eq!(WOKEN.load(SeqCst), pdFALSE);
    assert_eq!(notes(), vec![4, 5]);
}

extern "C" fn wrong_context(_arg: *mut c_void) {
    let sem = SEM.load(SeqCst);
    // A FromISR give from Task Context.
    let before = ASSERT_HITS.load(SeqCst);
    let mut woken: BaseType_t = pdFALSE;
    let _ = xSemaphoreGiveFromISR(sem, &mut woken);
    VALUES[0].store(ASSERT_HITS.load(SeqCst) - before, SeqCst);
    // Other FromISR services from Task Context.
    let before = ASSERT_HITS.load(SeqCst);
    let _ = xTaskGetTickCountFromISR();
    VALUES[1].store(ASSERT_HITS.load(SeqCst) - before, SeqCst);
    let before = ASSERT_HITS.load(SeqCst);
    let _ = xTaskResumeFromISR(xTaskGetCurrentTaskHandle(), &mut woken);
    VALUES[2].store(ASSERT_HITS.load(SeqCst) - before, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn fromisr_services_called_from_a_task_run_the_assertion_hook() {
    let _guard = test_lock();
    clear();
    spawn(wrong_context, c"wrong", 1);
    vTaskStartScheduler();
    let seen: Vec<u32> = VALUES[..3].iter().map(|slot| slot.load(SeqCst)).collect();
    // Assertion-hook runs for xSemaphoreGiveFromISR, xTaskGetTickCountFromISR, and xTaskResumeFromISR
    // called from a task.
    assert_eq!(seen, vec![1, 1, 1]);
}
