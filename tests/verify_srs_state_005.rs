//! Host verification for SRS-STATE-005, written from the requirement text and STD-STATE-005.
//!
//! @relation(SRS-STATE-005)
//!
//! SRS-STATE-005: The OxideRTOS CSCI shall not perform a task context switch while the scheduler is
//! suspended by vTaskSuspendAll.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static LOG: [AtomicU32; 32] = [const { AtomicU32::new(0) }; 32];
static LEN: AtomicU32 = AtomicU32::new(0);
static SEM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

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

extern "C" fn high(_arg: *mut c_void) {
    let _ = xSemaphoreTake(SEM.load(SeqCst), portMAX_DELAY);
    note(3);
    vTaskEndScheduler();
}

extern "C" fn low_gives_while_suspended(_arg: *mut c_void) {
    vTaskSuspendAll();
    let _ = xSemaphoreGive(SEM.load(SeqCst));
    note(1);
    taskYIELD();
    note(2);
    let _ = xTaskResumeAll();
    note(9);
}

#[test]
fn a_task_readied_by_a_give_waits_for_resume() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    SEM.store(xSemaphoreCreateBinary(), SeqCst);
    spawn(high, c"high", 3);
    spawn(low_gives_while_suspended, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2, 3]);
}

extern "C" fn high_delayed(_arg: *mut c_void) {
    vTaskDelay(2);
    note(3);
    vTaskEndScheduler();
}

extern "C" fn low_ticks_while_suspended(_arg: *mut c_void) {
    vTaskSuspendAll();
    // The higher-priority task's delay ends inside these ticks.
    for _ in 0..5 {
        xPortSysTickHandler();
    }
    note(1);
    // An interrupt that enters and returns does not switch either.
    vPortSimulateInterruptEnter();
    vPortSimulateInterruptExit();
    note(2);
    let _ = xTaskResumeAll();
    note(9);
}

#[test]
fn ticks_and_interrupt_exits_while_suspended_do_not_switch() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    spawn(high_delayed, c"high", 3);
    spawn(low_ticks_while_suspended, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2, 3]);
}

extern "C" fn equal_peer(_arg: *mut c_void) {
    note(3);
    vTaskEndScheduler();
}

extern "C" fn yields_while_suspended(_arg: *mut c_void) {
    vTaskSuspendAll();
    taskYIELD();
    note(1);
    vTaskDelay(0);
    note(2);
    let _ = xTaskResumeAll();
    taskYIELD();
    note(9);
}

#[test]
fn yield_while_suspended_does_not_switch_to_an_equal_task() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    spawn(yields_while_suspended, c"first", 2);
    spawn(equal_peer, c"peer", 2);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2, 3]);
}
