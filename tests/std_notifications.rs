//! Host development checks for task notifications.
//!
//! These checks are written from the Software Test Description cases in
//! `reqs/std/notifications.sdoc`. They run on the hosted build. They do not replace the bench
//! procedure and they are not qualification evidence. Where a case uses a pin and an analyzer,
//! these checks record order and tick counts in atomics instead. Each check names its case and
//! carries its own requirement trace.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::*;

/// Marks a record slot that the test application did not write.
const UNSET: u32 = 0xDEAD_BEEF;

static REC: [AtomicU32; 24] = [const { AtomicU32::new(UNSET) }; 24];

fn put(slot: usize, value: u32) {
    REC[slot].store(value, Ordering::SeqCst);
}

fn got(slot: usize) -> u32 {
    REC[slot].load(Ordering::SeqCst)
}

fn asserts() -> u32 {
    ASSERT_HITS.load(Ordering::SeqCst)
}

fn clear_record() {
    for slot in &REC {
        slot.store(UNSET, Ordering::SeqCst);
    }
}

fn spawn(entry: TaskFunction_t, label: &CStr, priority: UBaseType_t, handle: *mut TaskHandle_t) {
    let code = xTaskCreate(entry, label.as_ptr(), 2048, core::ptr::null_mut(), priority, handle);
    assert_eq!(code, pdPASS);
}

/// The last legal index of the notification array.
const LAST: UBaseType_t = (configTASK_NOTIFICATION_ARRAY_ENTRIES - 1) as UBaseType_t;
/// The first index past the notification array.
const PAST: UBaseType_t = configTASK_NOTIFICATION_ARRAY_ENTRIES as UBaseType_t;

extern "C" fn array_length_app(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    let before = asserts();
    put(0, xTaskNotifyIndexed(me, 0, 1, eNotifyAction::eSetBits) as u32);
    put(1, xTaskNotifyIndexed(me, LAST, 1, eNotifyAction::eSetBits) as u32);
    put(2, asserts().wrapping_sub(before));
    let before = asserts();
    put(3, xTaskNotifyIndexed(me, PAST, 1, eNotifyAction::eSetBits) as u32);
    put(4, asserts().wrapping_sub(before));
    vTaskEndScheduler();
}

/// STD-NTF-001: Notification array length
/// @relation(SRS-NTF-001)
#[test]
fn std_ntf_001_notification_array_length() {
    let _guard = test_lock();
    clear_record();
    spawn(Some(array_length_app), c"ntf-001", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(got(0), pdPASS as u32, "index 0 succeeds");
    assert_eq!(got(1), pdPASS as u32, "index N minus 1 succeeds");
    assert_eq!(got(2), 0, "the in-range indexes do not run the assertion hook");
    assert_eq!(got(3), pdFAIL as u32, "index N does not succeed");
    assert_eq!(got(4), 1, "index N runs the assertion hook once");
}

/// Reads the value of entry zero without changing it.
fn value_of(task: TaskHandle_t) -> u32 {
    ulTaskNotifyValueClear(task, 0)
}

/// Stores a value in entry zero of the calling task and leaves no notification pending.
fn preset(value: u32) {
    let me = xTaskGetCurrentTaskHandle();
    let _ = xTaskNotify(me, value, eNotifyAction::eSetValueWithOverwrite);
    let _ = xTaskNotifyWait(0, 0, core::ptr::null_mut(), 0);
}

extern "C" fn no_action_app(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    preset(5);
    put(0, xTaskNotify(me, 0xFFFF_FFFF, eNotifyAction::eNoAction) as u32);
    put(1, value_of(me));
    let mut waited = 0u32;
    let start = xTaskGetTickCount();
    put(2, xTaskNotifyWait(0, 0, &mut waited, 5) as u32);
    put(3, xTaskGetTickCount().wrapping_sub(start));
    put(4, waited);
    // A second eNoAction while a notification is already pending, through the indexed name.
    let _ = xTaskNotify(me, 0, eNotifyAction::eNoAction);
    put(
        5,
        xTaskNotifyIndexed(me, 0, 0xFFFF_FFFF, eNotifyAction::eNoAction) as u32,
    );
    put(6, value_of(me));
    put(7, xTaskNotifyWait(0, 0, core::ptr::null_mut(), 0) as u32);
    vTaskEndScheduler();
}

/// STD-NTF-002-01: Notify with no action
/// @relation(LLR-NTF-002-01)
#[test]
fn std_ntf_002_01_notify_with_no_action() {
    let _guard = test_lock();
    clear_record();
    spawn(Some(no_action_app), c"ntf-002-01", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(got(0), pdPASS as u32, "eNoAction returns pdPASS");
    assert_eq!(got(1), 5, "the value remains 5");
    assert_eq!(got(2), pdTRUE as u32, "the wait finds a pending notification");
    assert_eq!(got(3), 0, "the wait returns without blocking");
    assert_eq!(got(4), 5, "the waited value is 5");
    assert_eq!(
        got(5),
        pdPASS as u32,
        "eNoAction returns pdPASS when one is already pending"
    );
    assert_eq!(got(6), 5, "the value still remains 5");
    assert_eq!(got(7), pdTRUE as u32, "the notification is still pending");
}

extern "C" fn set_bits_app(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    preset(0x1);
    put(0, xTaskNotify(me, 0x4, eNotifyAction::eSetBits) as u32);
    let mut waited = 0u32;
    put(1, xTaskNotifyWait(0, 0, &mut waited, 0) as u32);
    put(2, waited);
    // No bits: the value stays and the notification still pends.
    put(3, xTaskNotify(me, 0, eNotifyAction::eSetBits) as u32);
    put(4, xTaskNotifyWait(0, 0, &mut waited, 0) as u32);
    put(5, waited);
    // All bits, through the indexed name.
    put(
        6,
        xTaskNotifyIndexed(me, 0, 0xFFFF_FFFF, eNotifyAction::eSetBits) as u32,
    );
    put(7, xTaskNotifyWait(0, 0, &mut waited, 0) as u32);
    put(8, waited);
    vTaskEndScheduler();
}

/// STD-NTF-002-02: Notify by setting bits
/// @relation(LLR-NTF-002-02)
#[test]
fn std_ntf_002_02_notify_by_setting_bits() {
    let _guard = test_lock();
    clear_record();
    spawn(Some(set_bits_app), c"ntf-002-02", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(got(0), pdPASS as u32, "eSetBits returns pdPASS");
    assert_eq!(got(1), pdTRUE as u32, "the wait finds the notification");
    assert_eq!(got(2), 0x5, "the waited value is 0x5");
    assert_eq!(got(3), pdPASS as u32, "eSetBits with no bits returns pdPASS");
    assert_eq!(got(4), pdTRUE as u32, "eSetBits with no bits pends the notification");
    assert_eq!(got(5), 0x5, "eSetBits with no bits leaves the value");
    assert_eq!(got(6), pdPASS as u32, "eSetBits with all bits returns pdPASS");
    assert_eq!(got(7), pdTRUE as u32);
    assert_eq!(got(8), 0xFFFF_FFFF, "all notified bits are set");
}

extern "C" fn increment_app(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    preset(7);
    put(0, xTaskNotify(me, 99, eNotifyAction::eIncrement) as u32);
    let mut waited = 0u32;
    put(1, xTaskNotifyWait(0, 0, &mut waited, 0) as u32);
    put(2, waited);
    // The largest value, through the indexed name.
    preset(0xFFFF_FFFF);
    put(3, xTaskNotifyIndexed(me, 0, 0, eNotifyAction::eIncrement) as u32);
    put(4, xTaskNotifyWait(0, 0, &mut waited, 0) as u32);
    put(5, waited);
    // xTaskNotifyGive uses the same action.
    preset(7);
    put(6, xTaskNotifyGive(me) as u32);
    put(7, xTaskNotifyWait(0, 0, &mut waited, 0) as u32);
    put(8, waited);
    vTaskEndScheduler();
}

/// STD-NTF-002-03: Notify by increment
/// @relation(LLR-NTF-002-03)
#[test]
fn std_ntf_002_03_notify_by_increment() {
    let _guard = test_lock();
    clear_record();
    spawn(Some(increment_app), c"ntf-002-03", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(got(0), pdPASS as u32, "eIncrement returns pdPASS");
    assert_eq!(got(1), pdTRUE as u32, "the wait finds the notification");
    assert_eq!(got(2), 8, "the waited value is 8");
    assert_eq!(got(3), pdPASS as u32);
    assert_eq!(got(4), pdTRUE as u32);
    assert_eq!(got(5), 0, "one added to the largest value wraps to zero");
    assert_eq!(got(6), pdPASS as u32, "xTaskNotifyGive returns pdPASS");
    assert_eq!(got(7), pdTRUE as u32);
    assert_eq!(got(8), 8, "xTaskNotifyGive adds one");
}

extern "C" fn overwrite_app(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    preset(0);
    put(0, xTaskNotify(me, 1, eNotifyAction::eSetValueWithOverwrite) as u32);
    put(1, xTaskNotify(me, 9, eNotifyAction::eSetValueWithOverwrite) as u32);
    let mut waited = 0u32;
    put(2, xTaskNotifyWait(0, 0, &mut waited, 0) as u32);
    put(3, waited);
    // No notification pending, through the indexed name.
    put(
        4,
        xTaskNotifyIndexed(me, 0, 4, eNotifyAction::eSetValueWithOverwrite) as u32,
    );
    put(5, xTaskNotifyWait(0, 0, &mut waited, 0) as u32);
    put(6, waited);
    vTaskEndScheduler();
}

/// STD-NTF-002-04: Notify by overwrite
/// @relation(LLR-NTF-002-04)
#[test]
fn std_ntf_002_04_notify_by_overwrite() {
    let _guard = test_lock();
    clear_record();
    spawn(Some(overwrite_app), c"ntf-002-04", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(got(0), pdPASS as u32, "the notification of 1 is pended");
    assert_eq!(got(1), pdPASS as u32, "the overwrite succeeds while one is pending");
    assert_eq!(got(2), pdTRUE as u32, "the wait finds the notification");
    assert_eq!(got(3), 9, "the waited value is 9");
    assert_eq!(got(4), pdPASS as u32, "the overwrite succeeds while none is pending");
    assert_eq!(got(5), pdTRUE as u32);
    assert_eq!(got(6), 4);
}

extern "C" fn without_overwrite_app(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    preset(0);
    put(0, xTaskNotify(me, 3, eNotifyAction::eSetValueWithoutOverwrite) as u32);
    put(1, value_of(me));
    put(2, xTaskNotify(me, 4, eNotifyAction::eSetValueWithoutOverwrite) as u32);
    put(3, value_of(me));
    // The indexed name fails the same way while the notification is pending.
    put(
        4,
        xTaskNotifyIndexed(me, 0, 6, eNotifyAction::eSetValueWithoutOverwrite) as u32,
    );
    put(5, value_of(me));
    let mut waited = 0u32;
    put(6, xTaskNotifyWait(0, 0, &mut waited, 0) as u32);
    put(7, waited);
    // After the wait no notification is pending, so the value is stored again.
    put(8, xTaskNotify(me, 4, eNotifyAction::eSetValueWithoutOverwrite) as u32);
    put(9, value_of(me));
    vTaskEndScheduler();
}

/// STD-NTF-002-05: Notify without overwrite
/// @relation(LLR-NTF-002-05)
#[test]
fn std_ntf_002_05_notify_without_overwrite() {
    let _guard = test_lock();
    clear_record();
    spawn(Some(without_overwrite_app), c"ntf-002-05", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(got(0), pdPASS as u32, "the first call returns pdPASS");
    assert_eq!(got(1), 3, "the first call stores the value");
    assert_eq!(got(2), pdFAIL as u32, "the second call returns pdFAIL");
    assert_eq!(got(3), 3, "the second call leaves the stored value unchanged");
    assert_eq!(got(4), pdFAIL as u32, "the indexed call returns pdFAIL");
    assert_eq!(got(5), 3, "the indexed call leaves the stored value unchanged");
    assert_eq!(got(6), pdTRUE as u32, "the first notification is still pending");
    assert_eq!(got(7), 3, "the waiter reads the first value");
    assert_eq!(got(8), pdPASS as u32, "a call after the wait returns pdPASS");
    assert_eq!(got(9), 4, "a call after the wait stores the value");
}
