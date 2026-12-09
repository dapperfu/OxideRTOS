//! Host verification for SRS-TASK-001, written from the requirement text and STD-TASK-001.
//!
//! @relation(SRS-TASK-001)
//!
//! SRS-TASK-001: The OxideRTOS CSCI shall create a task with xTaskCreate and xTaskCreateStatic using the
//! task function, name, stack depth in words, parameter, priority, and handle described by the FreeRTOS
//! Kernel V11.3.3 reference, returning the success or allocation-failure result that reference defines.

use core::cell::UnsafeCell;
use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

const DEPTH: u32 = 512;

struct Store {
    tcb: UnsafeCell<StaticTask_t>,
    stack: UnsafeCell<[StackType_t; DEPTH as usize]>,
}

// SAFETY: the kernel test lock serializes every use of this storage.
unsafe impl Sync for Store {}

static STORE: Store = Store {
    tcb: UnsafeCell::new(StaticTask_t { bytes: [0; 768] }),
    stack: UnsafeCell::new([0; DEPTH as usize]),
};

static RAN: AtomicU32 = AtomicU32::new(0);
static PARAM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static SELF: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static PRIO: AtomicU32 = AtomicU32::new(u32::MAX);
static NAME_OK: AtomicU32 = AtomicU32::new(0);

fn clear() {
    RAN.store(0, SeqCst);
    PARAM.store(core::ptr::null_mut(), SeqCst);
    SELF.store(core::ptr::null_mut(), SeqCst);
    PRIO.store(u32::MAX, SeqCst);
    NAME_OK.store(0, SeqCst);
}

extern "C" fn body(arg: *mut c_void) {
    RAN.fetch_add(1, SeqCst);
    PARAM.store(arg, SeqCst);
    SELF.store(xTaskGetCurrentTaskHandle(), SeqCst);
    PRIO.store(uxTaskPriorityGet(core::ptr::null_mut()), SeqCst);
    let name = unsafe { CStr::from_ptr(pcTaskGetName(core::ptr::null_mut())) };
    if name == c"worker" {
        NAME_OK.store(1, SeqCst);
    }
    vTaskEndScheduler();
}

#[test]
fn static_creation_succeeds_and_runs_the_task_with_its_arguments() {
    let _guard = test_lock();
    clear();
    let mut cookie = 0x5A5Au32;
    let arg = (&raw mut cookie).cast::<c_void>();
    let handle = xTaskCreateStatic(
        Some(body),
        c"worker".as_ptr(),
        DEPTH,
        arg,
        3,
        STORE.stack.get().cast(),
        STORE.tcb.get(),
    );
    assert!(!handle.is_null());
    vTaskStartScheduler();
    assert_eq!(RAN.load(SeqCst), 1);
    assert_eq!(PARAM.load(SeqCst), arg);
    assert_eq!(SELF.load(SeqCst), handle);
    assert_eq!(PRIO.load(SeqCst), 3);
    assert_eq!(NAME_OK.load(SeqCst), 1);
}

#[test]
fn static_creation_without_storage_returns_a_null_handle() {
    let _guard = test_lock();
    let none = xTaskCreateStatic(
        Some(body),
        c"worker".as_ptr(),
        DEPTH,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
        STORE.tcb.get(),
    );
    assert!(none.is_null());
    let none = xTaskCreateStatic(
        Some(body),
        c"worker".as_ptr(),
        DEPTH,
        core::ptr::null_mut(),
        1,
        STORE.stack.get().cast(),
        core::ptr::null_mut(),
    );
    assert!(none.is_null());
    assert_eq!(uxTaskGetNumberOfTasks(), 0);
}

#[test]
fn dynamic_creation_succeeds_writes_the_handle_and_runs_the_task() {
    let _guard = test_lock();
    clear();
    let mut cookie = 7u32;
    let arg = (&raw mut cookie).cast::<c_void>();
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    let free_before = xPortGetFreeHeapSize();
    let code = xTaskCreate(Some(body), c"worker".as_ptr(), DEPTH, arg, 2, &mut handle);
    assert_eq!(code, pdPASS);
    assert!(!handle.is_null());
    // The stack depth is a count of words, so the heap gives up at least that many words.
    let used = free_before - xPortGetFreeHeapSize();
    assert!(used >= DEPTH as usize * core::mem::size_of::<StackType_t>());
    vTaskStartScheduler();
    assert_eq!(RAN.load(SeqCst), 1);
    assert_eq!(PARAM.load(SeqCst), arg);
    assert_eq!(SELF.load(SeqCst), handle);
    assert_eq!(PRIO.load(SeqCst), 2);
    assert_eq!(NAME_OK.load(SeqCst), 1);
}

#[test]
fn dynamic_creation_with_a_null_handle_pointer_still_succeeds() {
    let _guard = test_lock();
    clear();
    let code = xTaskCreate(
        Some(body),
        c"worker".as_ptr(),
        DEPTH,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(RAN.load(SeqCst), 1);
}

#[test]
fn dynamic_creation_with_the_heap_exhausted_returns_the_allocation_failure_result() {
    let _guard = test_lock();
    clear();
    let mut blocks = Vec::new();
    loop {
        let block = pvPortMalloc(256);
        if block.is_null() {
            break;
        }
        blocks.push(block);
    }
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    let code = xTaskCreate(
        Some(body),
        c"worker".as_ptr(),
        DEPTH,
        core::ptr::null_mut(),
        1,
        &mut handle,
    );
    assert_eq!(code, errCOULD_NOT_ALLOCATE_REQUIRED_MEMORY);
    assert!(handle.is_null());
    assert_eq!(uxTaskGetNumberOfTasks(), 0);
    for block in blocks {
        vPortFree(block);
    }
}
