//! Host verification of the eNoAction notify action, written from the requirement text and STD-NTF-002-01.
//!
//! @relation(LLR-NTF-002-01)

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use oxide_rtos::{
    eNotifyAction, pdFALSE, pdPASS, pdTRUE, test_lock, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate,
    xTaskGenericNotify, xTaskGetCurrentTaskHandle, xTaskGetTickCount, xTaskNotifyWait,
};

static NOTIFY: AtomicI32 = AtomicI32::new(-1);
static WAIT: AtomicI32 = AtomicI32::new(-1);
static VALUE: AtomicU32 = AtomicU32::new(0);
static ELAPSED: AtomicU32 = AtomicU32::new(u32::MAX);
static NOTIFY_PENDING: AtomicI32 = AtomicI32::new(-1);
static VALUE_PENDING: AtomicU32 = AtomicU32::new(0);
static AFTER: AtomicI32 = AtomicI32::new(-1);

extern "C" fn worker(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    let mut value = 0u32;
    // Preparation: a notification value of 5 with no notification pending.
    let _ = xTaskGenericNotify(me, 0, 5, eNotifyAction::eSetValueWithOverwrite, core::ptr::null_mut());
    let _ = xTaskNotifyWait(0, 0, &mut value, 0);
    // Nominal: eNoAction while clear pends a notification and leaves the value at 5.
    NOTIFY.store(
        xTaskGenericNotify(me, 0, 0xDEAD_BEEF, eNotifyAction::eNoAction, core::ptr::null_mut()),
        Ordering::SeqCst,
    );
    let start = xTaskGetTickCount();
    WAIT.store(xTaskNotifyWait(0, 0, &mut value, 10), Ordering::SeqCst);
    ELAPSED.store(xTaskGetTickCount().wrapping_sub(start), Ordering::SeqCst);
    VALUE.store(value, Ordering::SeqCst);
    // Boundary: eNoAction while a notification is already pending still leaves the value unchanged.
    let _ = xTaskGenericNotify(me, 0, 0, eNotifyAction::eNoAction, core::ptr::null_mut());
    NOTIFY_PENDING.store(
        xTaskGenericNotify(me, 0, 0x1234, eNotifyAction::eNoAction, core::ptr::null_mut()),
        Ordering::SeqCst,
    );
    let mut again = 0u32;
    let _ = xTaskNotifyWait(0, 0, &mut again, 0);
    VALUE_PENDING.store(again, Ordering::SeqCst);
    // The pending notification was consumed by that wait.
    AFTER.store(xTaskNotifyWait(0, 0, &mut again, 0), Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn no_action_pends_and_keeps_the_value() {
    let _guard = test_lock();
    assert_eq!(
        xTaskCreate(
            Some(worker),
            c"na".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(NOTIFY.load(Ordering::SeqCst), pdPASS, "eNoAction returns pdPASS");
    assert_eq!(
        WAIT.load(Ordering::SeqCst),
        pdTRUE,
        "the wait finds a pending notification"
    );
    assert_eq!(ELAPSED.load(Ordering::SeqCst), 0, "the wait returns without blocking");
    assert_eq!(VALUE.load(Ordering::SeqCst), 5, "the value remains 5");
    assert_eq!(
        NOTIFY_PENDING.load(Ordering::SeqCst),
        pdPASS,
        "eNoAction on a pending notification returns pdPASS"
    );
    assert_eq!(
        VALUE_PENDING.load(Ordering::SeqCst),
        5,
        "the value remains 5 when already pending"
    );
    assert_eq!(AFTER.load(Ordering::SeqCst), pdFALSE, "one notification was pending");
}
