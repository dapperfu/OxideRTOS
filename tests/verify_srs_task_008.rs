//! Host verification for SRS-TASK-008, written from the requirement text and STD-TASK-008-01 and
//! STD-TASK-008-02.
//!
//! @relation(SRS-TASK-008)
//!
//! SRS-TASK-008: The OxideRTOS CSCI shall set a task priority with vTaskPrioritySet and return a task
//! priority with uxTaskPriorityGet, treating a null handle as the calling task, as the FreeRTOS Kernel
//! V11.3.3 reference describes.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static LOG: [AtomicU32; 32] = [const { AtomicU32::new(0) }; 32];
static LEN: AtomicU32 = AtomicU32::new(0);
static OTHER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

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
            2048,
            core::ptr::null_mut(),
            priority,
            &mut handle
        ),
        pdPASS
    );
    handle
}

extern "C" fn quiet(_arg: *mut c_void) {
    vTaskDelay(portMAX_DELAY);
}

extern "C" fn setter(_arg: *mut c_void) {
    let other = OTHER.load(SeqCst);
    note(uxTaskPriorityGet(other));
    vTaskPrioritySet(other, 1);
    note(uxTaskPriorityGet(other));
    note(uxTaskPriorityGet(core::ptr::null_mut()));
    vTaskPrioritySet(core::ptr::null_mut(), 4);
    note(uxTaskPriorityGet(core::ptr::null_mut()));
    vTaskEndScheduler();
}

#[test]
fn set_values_are_returned_by_get_for_a_handle_and_for_null() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    let other = spawn(quiet, c"other", 3);
    OTHER.store(other, SeqCst);
    spawn(setter, c"setter", 5);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![3, 1, 5, 4]);
}

extern "C" fn low_raises(_arg: *mut c_void) {
    note(1);
    vTaskPrioritySet(OTHER.load(SeqCst), 3);
    note(3);
    vTaskEndScheduler();
}

extern "C" fn raised(_arg: *mut c_void) {
    note(2);
    note(uxTaskPriorityGet(core::ptr::null_mut()));
}

#[test]
fn raising_a_ready_task_above_the_caller_preempts() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    spawn(low_raises, c"low", 2);
    let other = spawn(raised, c"raised", 1);
    OTHER.store(other, SeqCst);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2, 3, 3]);
}
