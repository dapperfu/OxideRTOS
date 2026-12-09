//! Host verification for SRS-TASK-004, written from the requirement text and STD-TASK-004.
//!
//! @relation(SRS-TASK-004)
//!
//! SRS-TASK-004: The OxideRTOS CSCI shall remove from scheduling the task vTaskDelete identifies, treating
//! a null handle as the calling task and releasing dynamically allocated kernel memory of that task as the
//! FreeRTOS Kernel V11.3.3 reference describes.

use core::cell::UnsafeCell;
use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, AtomicUsize, Ordering::SeqCst};
use oxide_rtos::*;

struct Store {
    tcb: UnsafeCell<StaticTask_t>,
    stack: UnsafeCell<[StackType_t; 1024]>,
}

// SAFETY: the kernel test lock serializes every use of this storage.
unsafe impl Sync for Store {}

static STORE: Store = Store {
    tcb: UnsafeCell::new(StaticTask_t { bytes: [0; 768] }),
    stack: UnsafeCell::new([0; 1024]),
};

static VICTIM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static VICTIM_RUNS: AtomicU32 = AtomicU32::new(0);
static AFTER_SELF_DELETE: AtomicU32 = AtomicU32::new(0);
static STATE: AtomicU32 = AtomicU32::new(u32::MAX);
static FREE_BEFORE: AtomicUsize = AtomicUsize::new(0);
static FREE_AFTER: AtomicUsize = AtomicUsize::new(0);
static DONE: AtomicU32 = AtomicU32::new(0);

fn clear() {
    VICTIM.store(core::ptr::null_mut(), SeqCst);
    VICTIM_RUNS.store(0, SeqCst);
    AFTER_SELF_DELETE.store(0, SeqCst);
    STATE.store(u32::MAX, SeqCst);
    FREE_BEFORE.store(0, SeqCst);
    FREE_AFTER.store(0, SeqCst);
    DONE.store(0, SeqCst);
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

/// Runs once per wake, so every run after deletion is counted.
extern "C" fn periodic_victim(_arg: *mut c_void) {
    loop {
        VICTIM_RUNS.fetch_add(1, SeqCst);
        vTaskDelay(2);
    }
}

static RUNS_AT_DELETE: AtomicU32 = AtomicU32::new(0);

extern "C" fn deleter_counting(_arg: *mut c_void) {
    vTaskDelay(5);
    vTaskDelete(VICTIM.load(SeqCst));
    RUNS_AT_DELETE.store(VICTIM_RUNS.load(SeqCst), SeqCst);
    STATE.store(eTaskGetState(VICTIM.load(SeqCst)) as u32, SeqCst);
    vTaskDelay(20);
    DONE.store(1, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn deleted_named_task_does_not_run_again() {
    let _guard = test_lock();
    clear();
    let victim = spawn(periodic_victim, c"victim", 2);
    VICTIM.store(victim, SeqCst);
    spawn(deleter_counting, c"deleter", 1);
    vTaskStartScheduler();
    assert_eq!(DONE.load(SeqCst), 1);
    assert!(RUNS_AT_DELETE.load(SeqCst) >= 1);
    assert_eq!(VICTIM_RUNS.load(SeqCst), RUNS_AT_DELETE.load(SeqCst));
}

extern "C" fn self_deleter(_arg: *mut c_void) {
    vTaskDelete(core::ptr::null_mut());
    AFTER_SELF_DELETE.store(1, SeqCst);
}

extern "C" fn observer(_arg: *mut c_void) {
    vTaskDelay(3);
    STATE.store(eTaskGetState(VICTIM.load(SeqCst)) as u32, SeqCst);
    DONE.store(1, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn null_handle_deletes_the_caller_and_does_not_return() {
    let _guard = test_lock();
    clear();
    let me = spawn(self_deleter, c"self", 2);
    VICTIM.store(me, SeqCst);
    spawn(observer, c"observer", 1);
    vTaskStartScheduler();
    assert_eq!(DONE.load(SeqCst), 1);
    assert_eq!(AFTER_SELF_DELETE.load(SeqCst), 0);
    let state = STATE.load(SeqCst);
    assert!(state == eTaskState::eDeleted as u32 || state == eTaskState::eInvalid as u32);
}

extern "C" fn blocked_forever(_arg: *mut c_void) {
    vTaskDelay(portMAX_DELAY);
    VICTIM_RUNS.fetch_add(1, SeqCst);
}

extern "C" fn heap_deleter(_arg: *mut c_void) {
    FREE_BEFORE.store(xPortGetFreeHeapSize(), SeqCst);
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    let _ = xTaskCreate(
        Some(blocked_forever),
        c"heap".as_ptr(),
        1024,
        core::ptr::null_mut(),
        2,
        &mut handle,
    );
    vTaskDelete(handle);
    // Give the idle task time to release the memory of the deleted task.
    vTaskDelay(5);
    FREE_AFTER.store(xPortGetFreeHeapSize(), SeqCst);
    DONE.store(1, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn deleting_a_dynamic_task_releases_its_kernel_memory() {
    let _guard = test_lock();
    clear();
    spawn(heap_deleter, c"heap-del", 1);
    vTaskStartScheduler();
    assert_eq!(DONE.load(SeqCst), 1);
    assert_eq!(VICTIM_RUNS.load(SeqCst), 0);
    assert_eq!(FREE_AFTER.load(SeqCst), FREE_BEFORE.load(SeqCst));
}

extern "C" fn static_deleter(_arg: *mut c_void) {
    FREE_BEFORE.store(xPortGetFreeHeapSize(), SeqCst);
    vTaskDelete(VICTIM.load(SeqCst));
    vTaskDelay(5);
    FREE_AFTER.store(xPortGetFreeHeapSize(), SeqCst);
    STATE.store(eTaskGetState(VICTIM.load(SeqCst)) as u32, SeqCst);
    DONE.store(1, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn deleting_a_static_task_leaves_the_storage_with_the_caller() {
    let _guard = test_lock();
    clear();
    let handle = xTaskCreateStatic(
        Some(blocked_forever),
        c"static".as_ptr(),
        1024,
        core::ptr::null_mut(),
        2,
        STORE.stack.get().cast(),
        STORE.tcb.get(),
    );
    VICTIM.store(handle, SeqCst);
    spawn(static_deleter, c"st-del", 1);
    vTaskStartScheduler();
    assert_eq!(DONE.load(SeqCst), 1);
    assert_eq!(VICTIM_RUNS.load(SeqCst), 0);
    assert_eq!(FREE_AFTER.load(SeqCst), FREE_BEFORE.load(SeqCst));
    let state = STATE.load(SeqCst);
    assert!(state == eTaskState::eDeleted as u32 || state == eTaskState::eInvalid as u32);
}
