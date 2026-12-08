//! Host verification of the eSetValueWithoutOverwrite notify action, written from the requirement text and STD-NTF-002-05.
//!
//! @relation(LLR-NTF-002-05)

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use oxide_rtos::{
    eNotifyAction, pdFAIL, pdPASS, pdTRUE, test_lock, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate,
    xTaskGenericNotify, xTaskGetCurrentTaskHandle, xTaskNotifyWait,
};

static FIRST: AtomicI32 = AtomicI32::new(-1);
static SECOND: AtomicI32 = AtomicI32::new(-1);
static WAIT: AtomicI32 = AtomicI32::new(-1);
static VALUE: AtomicU32 = AtomicU32::new(0);
static THIRD: AtomicI32 = AtomicI32::new(-1);
static THIRD_VALUE: AtomicU32 = AtomicU32::new(0);

extern "C" fn worker(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    let mut value = 0u32;
    // Preparation: no notification pending.
    let _ = xTaskNotifyWait(0, 0, &mut value, 0);
    FIRST.store(
        xTaskGenericNotify(
            me,
            0,
            3,
            eNotifyAction::eSetValueWithoutOverwrite,
            core::ptr::null_mut(),
        ),
        Ordering::SeqCst,
    );
    SECOND.store(
        xTaskGenericNotify(
            me,
            0,
            4,
            eNotifyAction::eSetValueWithoutOverwrite,
            core::ptr::null_mut(),
        ),
        Ordering::SeqCst,
    );
    WAIT.store(xTaskNotifyWait(0, 0, &mut value, 0), Ordering::SeqCst);
    VALUE.store(value, Ordering::SeqCst);
    // After the wait consumed the notification, the action stores again.
    THIRD.store(
        xTaskGenericNotify(
            me,
            0,
            6,
            eNotifyAction::eSetValueWithoutOverwrite,
            core::ptr::null_mut(),
        ),
        Ordering::SeqCst,
    );
    let _ = xTaskNotifyWait(0, 0, &mut value, 0);
    THIRD_VALUE.store(value, Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn without_overwrite_fails_while_pending() {
    let _guard = test_lock();
    assert_eq!(
        xTaskCreate(
            Some(worker),
            c"nw".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(FIRST.load(Ordering::SeqCst), pdPASS, "the first call returns pdPASS");
    assert_eq!(SECOND.load(Ordering::SeqCst), pdFAIL, "the second call returns pdFAIL");
    assert_eq!(WAIT.load(Ordering::SeqCst), pdTRUE);
    assert_eq!(VALUE.load(Ordering::SeqCst), 3, "the first value remains");
    assert_eq!(THIRD.load(Ordering::SeqCst), pdPASS);
    assert_eq!(THIRD_VALUE.load(Ordering::SeqCst), 6);
}
