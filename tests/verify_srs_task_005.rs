//! Host verification for SRS-TASK-005, written from the requirement text and STD-TASK-005.
//!
//! @relation(SRS-TASK-005)
//!
//! SRS-TASK-005: The OxideRTOS CSCI shall block the calling task in vTaskDelay for the given tick count
//! measured from the call, rescheduling on a delay of zero ticks as the FreeRTOS Kernel V11.3.3 reference
//! describes.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static LOG: [AtomicU32; 32] = [const { AtomicU32::new(0) }; 32];
static LEN: AtomicU32 = AtomicU32::new(0);
static START: AtomicU32 = AtomicU32::new(0);
static END: AtomicU32 = AtomicU32::new(0);
static OTHER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static STATE: AtomicU32 = AtomicU32::new(0);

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
    START.store(0, SeqCst);
    END.store(0, SeqCst);
    STATE.store(0, SeqCst);
    OTHER.store(core::ptr::null_mut(), SeqCst);
}

fn spawn(entry: extern "C" fn(*mut c_void), label: &CStr, priority: u32) -> TaskHandle_t {
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    let code = xTaskCreate(
        Some(entry),
        label.as_ptr(),
        2048,
        core::ptr::null_mut(),
        priority,
        &mut handle,
    );
    assert_eq!(code, pdPASS);
    handle
}

extern "C" fn delay_ten(_arg: *mut c_void) {
    START.store(xTaskGetTickCount(), SeqCst);
    vTaskDelay(10);
    END.store(xTaskGetTickCount(), SeqCst);
    vTaskEndScheduler();
}

extern "C" fn delay_one(_arg: *mut c_void) {
    START.store(xTaskGetTickCount(), SeqCst);
    vTaskDelay(1);
    END.store(xTaskGetTickCount(), SeqCst);
    vTaskEndScheduler();
}

/// Each delay is measured from its own call, not from the previous wake time.
extern "C" fn delay_after_work(_arg: *mut c_void) {
    vTaskDelay(3);
    for _ in 0..4 {
        xPortSysTickHandler();
    }
    START.store(xTaskGetTickCount(), SeqCst);
    vTaskDelay(5);
    END.store(xTaskGetTickCount(), SeqCst);
    vTaskEndScheduler();
}

extern "C" fn zero_first(_arg: *mut c_void) {
    START.store(xTaskGetTickCount(), SeqCst);
    note(1);
    vTaskDelay(0);
    note(3);
    END.store(xTaskGetTickCount(), SeqCst);
    vTaskEndScheduler();
}

extern "C" fn zero_peer(_arg: *mut c_void) {
    note(2);
}

extern "C" fn zero_alone(_arg: *mut c_void) {
    note(1);
    vTaskDelay(0);
    note(3);
    vTaskEndScheduler();
}

extern "C" fn lower_peer(_arg: *mut c_void) {
    note(2);
}

extern "C" fn wait_forever(_arg: *mut c_void) {
    vTaskDelay(portMAX_DELAY);
    note(99);
    vTaskEndScheduler();
}

extern "C" fn tick_watcher(_arg: *mut c_void) {
    for _ in 0..100 {
        xPortSysTickHandler();
    }
    let other = OTHER.load(SeqCst);
    STATE.store(eTaskGetState(other) as u32, SeqCst);
    note(1);
    vTaskEndScheduler();
}

#[test]
fn delay_of_ten_ticks_blocks_for_ten_ticks() {
    let _guard = test_lock();
    clear();
    spawn(delay_ten, c"delay10", 1);
    vTaskStartScheduler();
    assert_eq!(END.load(SeqCst).wrapping_sub(START.load(SeqCst)), 10);
}

#[test]
fn delay_of_one_tick_blocks_for_one_tick() {
    let _guard = test_lock();
    clear();
    spawn(delay_one, c"delay1", 1);
    vTaskStartScheduler();
    assert_eq!(END.load(SeqCst).wrapping_sub(START.load(SeqCst)), 1);
}

#[test]
fn delay_is_measured_from_the_call() {
    let _guard = test_lock();
    clear();
    spawn(delay_after_work, c"relative", 1);
    vTaskStartScheduler();
    assert_eq!(START.load(SeqCst), 7);
    assert_eq!(END.load(SeqCst), 12);
}

#[test]
fn zero_delay_runs_the_ready_equal_priority_task_then_returns() {
    let _guard = test_lock();
    clear();
    spawn(zero_first, c"zero-a", 1);
    spawn(zero_peer, c"zero-b", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2, 3]);
    assert_eq!(END.load(SeqCst), START.load(SeqCst));
}

#[test]
fn zero_delay_with_no_equal_priority_task_continues_the_caller() {
    let _guard = test_lock();
    clear();
    spawn(zero_alone, c"zero-only", 2);
    spawn(lower_peer, c"lower", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 3]);
}

#[test]
fn max_delay_keeps_the_task_blocked() {
    let _guard = test_lock();
    clear();
    let waiter = spawn(wait_forever, c"forever", 2);
    OTHER.store(waiter, SeqCst);
    spawn(tick_watcher, c"watcher", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1]);
    assert_eq!(STATE.load(SeqCst), eTaskState::eBlocked as u32);
}
