//! Host verification for LLR-TASK-011-03, written from the requirement text and STD-TASK-011-03.
//!
//! @relation(LLR-TASK-011-03)
//!
//! LLR-TASK-011-03: The OxideRTOS CSCI shall return the calling task handle from
//! xTaskGetCurrentTaskHandle with the meaning the FreeRTOS Kernel V11.3.3 reference gives that name.

use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, Ordering::SeqCst};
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

static SEEN_STATIC: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static SEEN_DYNAMIC: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

extern "C" fn static_body(_arg: *mut c_void) {
    SEEN_STATIC.store(xTaskGetCurrentTaskHandle(), SeqCst);
    vTaskDelay(1);
}

extern "C" fn dynamic_body(_arg: *mut c_void) {
    SEEN_DYNAMIC.store(xTaskGetCurrentTaskHandle(), SeqCst);
    vTaskDelay(3);
    vTaskEndScheduler();
}

#[test]
fn each_task_sees_its_own_creation_handle() {
    let _guard = test_lock();
    SEEN_STATIC.store(core::ptr::null_mut(), SeqCst);
    SEEN_DYNAMIC.store(core::ptr::null_mut(), SeqCst);
    let static_handle = xTaskCreateStatic(
        Some(static_body),
        c"static".as_ptr(),
        1024,
        core::ptr::null_mut(),
        2,
        STORE.stack.get().cast(),
        STORE.tcb.get(),
    );
    assert!(!static_handle.is_null());
    let mut dynamic_handle: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(
            Some(dynamic_body),
            c"dynamic".as_ptr(),
            1024,
            core::ptr::null_mut(),
            1,
            &mut dynamic_handle
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(SEEN_STATIC.load(SeqCst), static_handle);
    assert_eq!(SEEN_DYNAMIC.load(SeqCst), dynamic_handle);
    assert_ne!(static_handle, dynamic_handle);
}
