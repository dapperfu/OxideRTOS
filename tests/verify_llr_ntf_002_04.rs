//! Host verification of the eSetValueWithOverwrite notify action, written from the requirement text and STD-NTF-002-04.
//!
//! @relation(LLR-NTF-002-04)

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use oxide_rtos::{
    eNotifyAction, pdFALSE, pdPASS, pdTRUE, test_lock, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate,
    xTaskGenericNotify, xTaskGetCurrentTaskHandle, xTaskNotifyWait,
};

static FIRST: AtomicI32 = AtomicI32::new(-1);
static OVERWRITE: AtomicI32 = AtomicI32::new(-1);
static WAIT: AtomicI32 = AtomicI32::new(-1);
static VALUE: AtomicU32 = AtomicU32::new(0);
static AFTER: AtomicI32 = AtomicI32::new(-1);
static CLEAR_CODE: AtomicI32 = AtomicI32::new(-1);
static CLEAR_VALUE: AtomicU32 = AtomicU32::new(0);

extern "C" fn worker(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    let mut value = 0u32;
    // Pend a notification of 1, then overwrite with 9 before any wait.
    FIRST.store(
        xTaskGenericNotify(me, 0, 1, eNotifyAction::eSetValueWithOverwrite, core::ptr::null_mut()),
        Ordering::SeqCst,
    );
    OVERWRITE.store(
        xTaskGenericNotify(me, 0, 9, eNotifyAction::eSetValueWithOverwrite, core::ptr::null_mut()),
        Ordering::SeqCst,
    );
    WAIT.store(xTaskNotifyWait(0, 0, &mut value, 0), Ordering::SeqCst);
    VALUE.store(value, Ordering::SeqCst);
    // Only one notification was pending.
    AFTER.store(xTaskNotifyWait(0, 0, &mut value, 0), Ordering::SeqCst);
    // With no notification pending, overwrite also stores the value, including zero.
    CLEAR_CODE.store(
        xTaskGenericNotify(me, 0, 0, eNotifyAction::eSetValueWithOverwrite, core::ptr::null_mut()),
        Ordering::SeqCst,
    );
    let _ = xTaskNotifyWait(0, 0, &mut value, 0);
    CLEAR_VALUE.store(value, Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn overwrite_replaces_a_pending_value() {
    let _guard = test_lock();
    CLEAR_VALUE.store(0xFFFF, Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(worker),
            c"ow".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(FIRST.load(Ordering::SeqCst), pdPASS);
    assert_eq!(
        OVERWRITE.load(Ordering::SeqCst),
        pdPASS,
        "the overwrite succeeds while pending"
    );
    assert_eq!(WAIT.load(Ordering::SeqCst), pdTRUE);
    assert_eq!(VALUE.load(Ordering::SeqCst), 9, "the waiter reads 9");
    assert_eq!(AFTER.load(Ordering::SeqCst), pdFALSE);
    assert_eq!(CLEAR_CODE.load(Ordering::SeqCst), pdPASS);
    assert_eq!(CLEAR_VALUE.load(Ordering::SeqCst), 0);
}
