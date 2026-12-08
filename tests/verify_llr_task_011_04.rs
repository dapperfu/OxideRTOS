//! Host verification for LLR-TASK-011-04, written from the requirement text and STD-TASK-011-04.
//!
//! @relation(LLR-TASK-011-04)
//!
//! LLR-TASK-011-04: The OxideRTOS CSCI shall return the task handle from xTaskGetHandle with the meaning
//! the FreeRTOS Kernel V11.3.3 reference gives that name.

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, Ordering::SeqCst};
use oxide_rtos::*;

static FOUND_ARM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::dangling_mut());
static FOUND_MISSING: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::dangling_mut());
static FOUND_SELF: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::dangling_mut());

extern "C" fn quiet(_arg: *mut c_void) {
    vTaskDelay(portMAX_DELAY);
}

extern "C" fn finder(_arg: *mut c_void) {
    FOUND_ARM.store(xTaskGetHandle(c"arm".as_ptr()), SeqCst);
    FOUND_MISSING.store(xTaskGetHandle(c"missing".as_ptr()), SeqCst);
    FOUND_SELF.store(xTaskGetHandle(c"finder".as_ptr()), SeqCst);
    vTaskEndScheduler();
}

#[test]
fn existing_name_returns_its_handle_and_missing_name_returns_null() {
    let _guard = test_lock();
    let mut arm: TaskHandle_t = core::ptr::null_mut();
    let mut finder_handle: TaskHandle_t = core::ptr::null_mut();
    let mut armor: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(
            Some(quiet),
            c"armor".as_ptr(),
            512,
            core::ptr::null_mut(),
            1,
            &mut armor
        ),
        pdPASS
    );
    assert_eq!(
        xTaskCreate(Some(quiet), c"arm".as_ptr(), 512, core::ptr::null_mut(), 1, &mut arm),
        pdPASS
    );
    assert_eq!(
        xTaskCreate(
            Some(finder),
            c"finder".as_ptr(),
            1024,
            core::ptr::null_mut(),
            2,
            &mut finder_handle
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(FOUND_ARM.load(SeqCst), arm);
    assert!(FOUND_MISSING.load(SeqCst).is_null());
    assert_eq!(FOUND_SELF.load(SeqCst), finder_handle);
}
