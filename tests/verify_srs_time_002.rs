//! Host verification for SRS-TIME-002, written from the requirement text and STD-TIME-002.
//!
//! @relation(SRS-TIME-002)
//!
//! SRS-TIME-002: When configUSE_PREEMPTION equals 0, the OxideRTOS CSCI shall switch tasks only at the
//! cooperative points the FreeRTOS Kernel V11.3.3 reference defines.
//!
//! The alternate image of STD-TIME-002 is the host preemption control set to cooperative.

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

extern "C" fn high(_arg: *mut c_void) {
    note(100);
    vTaskEndScheduler();
}

extern "C" fn low_spins_then_yields(_arg: *mut c_void) {
    // The higher-priority task becomes ready here, but cooperative scheduling does not switch.
    spawn(high, c"high", 3);
    note(1);
    for _ in 0..3 {
        xPortSysTickHandler();
    }
    note(2);
    taskYIELD();
    note(9);
}

#[test]
fn a_ready_higher_task_waits_for_the_yield() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    set_preemption(false);
    spawn(low_spins_then_yields, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2, 100]);
}

extern "C" fn high_delayed(_arg: *mut c_void) {
    vTaskDelay(1);
    note(100);
    vTaskEndScheduler();
}

extern "C" fn low_ticks_then_blocks(_arg: *mut c_void) {
    // The higher task's delay ends on the first of these ticks.
    for _ in 0..3 {
        xPortSysTickHandler();
    }
    note(1);
    vTaskDelay(5);
    note(9);
}

#[test]
fn a_tick_wake_waits_for_the_running_task_to_block() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    set_preemption(false);
    spawn(high_delayed, c"high", 3);
    spawn(low_ticks_then_blocks, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 100]);
}

extern "C" fn high_waits(_arg: *mut c_void) {
    let _ = xSemaphoreTake(SEM.load(SeqCst), portMAX_DELAY);
    note(100);
    vTaskEndScheduler();
}

extern "C" fn low_gives_from_task_and_isr(_arg: *mut c_void) {
    let _ = xSemaphoreGive(SEM.load(SeqCst));
    note(1);
    vTaskDelay(0);
    note(9);
}

#[test]
fn a_give_waits_for_a_cooperative_point() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    set_preemption(false);
    SEM.store(xSemaphoreCreateBinary(), SeqCst);
    spawn(high_waits, c"high", 3);
    spawn(low_gives_from_task_and_isr, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 100]);
}

extern "C" fn equal_peer(_arg: *mut c_void) {
    note(100);
    vTaskEndScheduler();
}

extern "C" fn equal_spins(_arg: *mut c_void) {
    for _ in 0..4 {
        xPortSysTickHandler();
    }
    note(1);
    taskYIELD();
    note(9);
}

#[test]
fn ticks_do_not_rotate_equal_tasks_without_preemption() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    set_preemption(false);
    spawn(equal_spins, c"first", 2);
    spawn(equal_peer, c"second", 2);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 100]);
}
