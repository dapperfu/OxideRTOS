//! Host verification of the notification array length, written from the requirement text and STD-NTF-001.
//!
//! @relation(SRS-NTF-001)

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use oxide_rtos::{
    configTASK_NOTIFICATION_ARRAY_ENTRIES, eNotifyAction, pdPASS, test_lock, vTaskEndScheduler, vTaskStartScheduler,
    xTaskCreate, xTaskGenericNotify, xTaskGenericNotifyWait, xTaskGetCurrentTaskHandle, ASSERT_HITS,
};

const N: usize = configTASK_NOTIFICATION_ARRAY_ENTRIES;

static FIRST: AtomicI32 = AtomicI32::new(-1);
static LAST: AtomicI32 = AtomicI32::new(-1);
static WAIT_LAST: AtomicI32 = AtomicI32::new(-1);
static VALUE_LAST: AtomicU32 = AtomicU32::new(0);
static ASSERTS_BEFORE_N: AtomicU32 = AtomicU32::new(0);
static ASSERTS_AFTER_N: AtomicU32 = AtomicU32::new(0);

extern "C" fn worker(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    let first = xTaskGenericNotify(
        me,
        0,
        0x11,
        eNotifyAction::eSetValueWithOverwrite,
        core::ptr::null_mut(),
    );
    FIRST.store(first, Ordering::SeqCst);
    let last = xTaskGenericNotify(
        me,
        (N - 1) as u32,
        0x22,
        eNotifyAction::eSetValueWithOverwrite,
        core::ptr::null_mut(),
    );
    LAST.store(last, Ordering::SeqCst);
    let mut value = 0u32;
    WAIT_LAST.store(
        xTaskGenericNotifyWait((N - 1) as u32, 0, 0, &mut value, 0),
        Ordering::SeqCst,
    );
    VALUE_LAST.store(value, Ordering::SeqCst);
    ASSERTS_BEFORE_N.store(ASSERT_HITS.load(Ordering::SeqCst), Ordering::SeqCst);
    let _ = xTaskGenericNotify(
        me,
        N as u32,
        0x33,
        eNotifyAction::eSetValueWithOverwrite,
        core::ptr::null_mut(),
    );
    ASSERTS_AFTER_N.store(ASSERT_HITS.load(Ordering::SeqCst), Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn array_length_is_the_configured_value() {
    // Inspection part of SRS-NTF-001: the array length is configTASK_NOTIFICATION_ARRAY_ENTRIES, at least one entry.
    const { assert!(N >= 1) };
}

#[test]
fn in_range_indexes_succeed_and_index_n_asserts() {
    let _guard = test_lock();
    let code = xTaskCreate(
        Some(worker),
        c"ntf001".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(FIRST.load(Ordering::SeqCst), pdPASS, "notify index 0");
    assert_eq!(LAST.load(Ordering::SeqCst), pdPASS, "notify index N-1");
    assert_eq!(
        WAIT_LAST.load(Ordering::SeqCst),
        pdPASS,
        "index N-1 holds a pending notification"
    );
    assert_eq!(
        VALUE_LAST.load(Ordering::SeqCst),
        0x22,
        "index N-1 holds the notified value"
    );
    assert!(
        ASSERTS_AFTER_N.load(Ordering::SeqCst) > ASSERTS_BEFORE_N.load(Ordering::SeqCst),
        "notify index N runs the assertion hook"
    );
}
