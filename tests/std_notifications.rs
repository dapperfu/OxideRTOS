//! Host development checks for task notifications.
//!
//! These checks are written from the Software Test Description cases in
//! `reqs/std/notifications.sdoc`. They run on the hosted build. They do not replace the bench
//! procedure and they are not qualification evidence. Where a case uses a pin and an analyzer,
//! these checks record order and tick counts in atomics instead. Each check names its case and
//! carries its own requirement trace.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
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

static WAITER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static ORDER: AtomicU32 = AtomicU32::new(0);

/// Returns the next place in the order of events. The first event gets 1.
fn next_place() -> u32 {
    ORDER.fetch_add(1, Ordering::SeqCst) + 1
}

extern "C" fn wait_app(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    let mut waited = 0u32;
    // Run 1: entry mask 0x0F and exit mask 0xF0 on a value of 0xFF. The other task notifies.
    preset(0xFF);
    put(0, next_place());
    put(1, xTaskNotifyWait(0x0F, 0xF0, &mut waited, portMAX_DELAY) as u32);
    put(2, next_place());
    put(3, waited);
    put(4, value_of(me));
    // Run 2: a timeout of 6 ticks and no notify.
    waited = 0;
    let start = xTaskGetTickCount();
    put(5, xTaskNotifyWait(0, 0, &mut waited, 6) as u32);
    put(6, xTaskGetTickCount().wrapping_sub(start));
    put(7, waited);
    // A zero timeout with nothing pending returns the timeout result at once.
    let start = xTaskGetTickCount();
    put(8, xTaskNotifyWait(0, 0, core::ptr::null_mut(), 0) as u32);
    put(9, xTaskGetTickCount().wrapping_sub(start));
    // A notification that is already pending is taken without blocking. The reference does not
    // clear the entry bits in that case. The exit bits are cleared.
    preset(0xFF);
    let _ = xTaskNotify(me, 0, eNotifyAction::eNoAction);
    let start = xTaskGetTickCount();
    put(10, xTaskNotifyWaitIndexed(0, 0x0F, 0xF0, &mut waited, 6) as u32);
    put(11, xTaskGetTickCount().wrapping_sub(start));
    put(12, waited);
    put(13, value_of(me));
    // An index past the array runs the assertion hook.
    let before = asserts();
    put(14, xTaskNotifyWaitIndexed(PAST, 0, 0, core::ptr::null_mut(), 0) as u32);
    put(15, asserts().wrapping_sub(before));
    vTaskEndScheduler();
}

extern "C" fn wait_notifier(_arg: *mut c_void) {
    let waiter = WAITER.load(Ordering::SeqCst) as TaskHandle_t;
    put(16, next_place());
    put(17, eTaskGetState(waiter) as u32);
    put(18, value_of(waiter));
    put(19, xTaskNotify(waiter, 0x100, eNotifyAction::eSetBits) as u32);
    put(20, next_place());
}

/// STD-NTF-003: Wait for notification
/// @relation(SRS-NTF-003)
#[test]
fn std_ntf_003_wait_for_notification() {
    let _guard = test_lock();
    clear_record();
    ORDER.store(0, Ordering::SeqCst);
    let mut waiter: TaskHandle_t = core::ptr::null_mut();
    spawn(Some(wait_app), c"ntf-003-wait", 2, &mut waiter);
    WAITER.store(waiter, Ordering::SeqCst);
    spawn(Some(wait_notifier), c"ntf-003-notify", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    // Run 1.
    assert_eq!(got(0), 1, "the waiter calls the wait first");
    assert_eq!(got(16), 2, "the notifier runs while the waiter is in the wait");
    assert_eq!(
        got(17),
        eTaskState::eBlocked as u32,
        "the waiter is blocked before the notification"
    );
    assert_eq!(got(18), 0xF0, "the entry bits are clear before the block");
    assert_eq!(got(19), pdPASS as u32);
    assert_eq!(got(2), 3, "the waiter returns when the notification arrives");
    assert_eq!(got(20), 4, "the notifier goes on after the waiter");
    assert_eq!(got(1), pdTRUE as u32, "the notified wait returns pdTRUE");
    assert_eq!(got(3), 0x1F0, "the waited value is the value before the exit clear");
    assert_eq!(got(4), 0x100, "the exit bits are clear afterward");
    // Run 2.
    assert_eq!(got(5), pdFALSE as u32, "the timeout returns pdFALSE");
    assert_eq!(got(6), 6, "the timeout lasts 6 ticks");
    assert_eq!(got(7), 0x100, "the timeout leaves the value");
    // Boundary and abnormal inputs.
    assert_eq!(
        got(8),
        pdFALSE as u32,
        "a zero timeout with nothing pending returns pdFALSE"
    );
    assert_eq!(got(9), 0, "a zero timeout does not block");
    assert_eq!(got(10), pdTRUE as u32, "a pending notification is found");
    assert_eq!(got(11), 0, "a pending notification does not block");
    assert_eq!(
        got(12),
        0xFF,
        "the entry bits are not cleared while a notification is pending"
    );
    assert_eq!(got(13), 0x0F, "the exit bits are clear afterward");
    assert_eq!(got(14), pdFALSE as u32, "an index past the array does not succeed");
    assert_eq!(got(15), 1, "an index past the array runs the assertion hook once");
}

extern "C" fn take_app(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    WAITER.store(me, Ordering::SeqCst);
    preset(0);
    // Step 1: store 3 and take with the clear argument true.
    for _ in 0..3 {
        let _ = xTaskNotifyGive(me);
    }
    put(0, ulTaskNotifyTake(pdTRUE, 0));
    put(1, value_of(me));
    // Step 2: store 3 and take with the clear argument false, twice.
    for _ in 0..3 {
        let _ = xTaskNotifyGive(me);
    }
    put(2, ulTaskNotifyTake(pdFALSE, 0));
    put(3, value_of(me));
    put(4, ulTaskNotifyTake(pdFALSE, 0));
    put(5, value_of(me));
    let _ = ulTaskNotifyTake(pdTRUE, 0);
    // Step 3: take from zero with a timeout of 4 ticks.
    put(6, value_of(me));
    let start = xTaskGetTickCount();
    put(7, ulTaskNotifyTake(pdTRUE, 4));
    put(8, xTaskGetTickCount().wrapping_sub(start));
    // A take from zero waits until another task makes the value non-zero.
    spawn(Some(take_giver), c"ntf-004-give", 1, core::ptr::null_mut());
    put(9, next_place());
    put(10, ulTaskNotifyTakeIndexed(0, pdFALSE, portMAX_DELAY));
    put(11, next_place());
    put(12, value_of(me));
    // A zero timeout from zero returns zero at once.
    let start = xTaskGetTickCount();
    put(13, ulTaskNotifyTake(pdFALSE, 0));
    put(14, xTaskGetTickCount().wrapping_sub(start));
    // The reference leaves no notification pending after a take.
    let _ = xTaskNotify(me, 0, eNotifyAction::eNoAction);
    put(15, ulTaskNotifyTake(pdTRUE, 0));
    put(16, xTaskNotifyWait(0, 0, core::ptr::null_mut(), 0) as u32);
    // An index past the array runs the assertion hook.
    let before = asserts();
    put(17, ulTaskNotifyTakeIndexed(PAST, pdTRUE, 0));
    put(18, asserts().wrapping_sub(before));
    vTaskEndScheduler();
}

extern "C" fn take_giver(_arg: *mut c_void) {
    let taker = WAITER.load(Ordering::SeqCst) as TaskHandle_t;
    put(19, next_place());
    put(20, eTaskGetState(taker) as u32);
    // The taker has the higher priority, so it runs on from here and ends the scheduler.
    let _ = xTaskNotifyGive(taker);
}

/// STD-NTF-004: Notification take
/// @relation(SRS-NTF-004)
#[test]
fn std_ntf_004_notification_take() {
    let _guard = test_lock();
    clear_record();
    ORDER.store(0, Ordering::SeqCst);
    spawn(Some(take_app), c"ntf-004-take", 2, core::ptr::null_mut());
    vTaskStartScheduler();
    // Step 1.
    assert_eq!(got(0), 3, "the true argument returns the value");
    assert_eq!(got(1), 0, "the true argument leaves zero");
    // Step 2.
    assert_eq!(got(2), 3, "the false argument returns the value");
    assert_eq!(got(3), 2, "the false argument decrements the value");
    assert_eq!(got(4), 2);
    assert_eq!(got(5), 1, "the false argument decrements the value again");
    // Step 3.
    assert_eq!(got(6), 0, "the value is zero before the timed take");
    assert_eq!(got(7), 0, "the timeout returns zero");
    assert_eq!(got(8), 4, "the timeout lasts 4 ticks");
    // Blocking take.
    assert_eq!(got(9), 1, "the taker calls the take first");
    assert_eq!(got(19), 2, "the giver runs while the taker is in the take");
    assert_eq!(
        got(20),
        eTaskState::eBlocked as u32,
        "the taker is blocked while the value is zero"
    );
    assert_eq!(got(11), 3, "the taker returns when the value is non-zero");
    assert_eq!(got(10), 1, "the take returns the value");
    assert_eq!(got(12), 0, "the false argument decrements the value to zero");
    // Boundary and abnormal inputs.
    assert_eq!(got(13), 0, "a zero timeout from zero returns zero");
    assert_eq!(got(14), 0, "a zero timeout does not block");
    assert_eq!(got(15), 0);
    assert_eq!(got(16), pdFALSE as u32, "no notification is pending after a take");
    assert_eq!(got(17), 0, "an index past the array returns zero");
    assert_eq!(got(18), 1, "an index past the array runs the assertion hook once");
}

extern "C" fn clear_app(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    preset(0);
    // Step 1: clear the state of a pending notification. The next wait blocks.
    let _ = xTaskNotify(me, 0, eNotifyAction::eNoAction);
    put(0, xTaskNotifyStateClear(me) as u32);
    let start = xTaskGetTickCount();
    put(1, xTaskNotifyWait(0, 0, core::ptr::null_mut(), 3) as u32);
    put(2, xTaskGetTickCount().wrapping_sub(start));
    // With nothing pending the state clear has nothing to clear.
    put(3, xTaskNotifyStateClear(me) as u32);
    // Step 2: clear selected bits of a value of 0xFF.
    let _ = xTaskNotify(me, 0xFF, eNotifyAction::eSetValueWithOverwrite);
    put(4, ulTaskNotifyValueClear(me, 0x0F));
    put(5, value_of(me));
    // The value clear does not clear the pending state.
    put(6, xTaskNotifyWait(0, 0, core::ptr::null_mut(), 0) as u32);
    // The state clear does not change the value. A null handle names the calling task.
    let _ = xTaskNotify(me, 0xAA, eNotifyAction::eSetValueWithOverwrite);
    put(7, xTaskNotifyStateClear(core::ptr::null_mut()) as u32);
    put(8, ulTaskNotifyValueClear(core::ptr::null_mut(), 0));
    // Step 3: the indexed names on the last index of the array.
    let _ = xTaskNotify(me, 0x33, eNotifyAction::eSetValueWithOverwrite);
    let _ = xTaskNotifyIndexed(me, LAST, 0xFF, eNotifyAction::eSetValueWithOverwrite);
    put(9, xTaskNotifyStateClearIndexed(me, LAST) as u32);
    let start = xTaskGetTickCount();
    put(10, xTaskNotifyWaitIndexed(LAST, 0, 0, core::ptr::null_mut(), 2) as u32);
    put(11, xTaskGetTickCount().wrapping_sub(start));
    put(12, ulTaskNotifyValueClearIndexed(me, LAST, 0x0F));
    put(13, ulTaskNotifyValueClearIndexed(me, LAST, 0));
    if LAST != 0 {
        // Index 0 keeps its value and its pending notification.
        put(14, value_of(me));
        put(15, xTaskNotifyWait(0, 0, core::ptr::null_mut(), 0) as u32);
    }
    // An index past the array runs the assertion hook.
    let before = asserts();
    put(16, xTaskNotifyStateClearIndexed(me, PAST) as u32);
    put(17, asserts().wrapping_sub(before));
    let before = asserts();
    put(18, ulTaskNotifyValueClearIndexed(me, PAST, 0xFF));
    put(19, asserts().wrapping_sub(before));
    vTaskEndScheduler();
}

/// STD-NTF-005: Clear notification state and value
/// @relation(SRS-NTF-005)
#[test]
fn std_ntf_005_clear_notification_state_and_value() {
    let _guard = test_lock();
    clear_record();
    spawn(Some(clear_app), c"ntf-005", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    // Step 1.
    assert_eq!(
        got(0),
        pdPASS as u32,
        "the state clear of a pending notification returns pdPASS"
    );
    assert_eq!(
        got(1),
        pdFALSE as u32,
        "the wait after the state clear finds nothing pending"
    );
    assert_eq!(got(2), 3, "the wait after the state clear blocks for its timeout");
    assert_eq!(
        got(3),
        pdFAIL as u32,
        "the state clear returns pdFAIL when nothing is pending"
    );
    // Step 2.
    assert_eq!(got(4), 0xFF, "the value clear returns the previous value");
    assert_eq!(got(5), 0xF0, "the value clear leaves the selected bits clear");
    assert_eq!(got(6), pdTRUE as u32, "the value clear leaves the notification pending");
    assert_eq!(
        got(7),
        pdPASS as u32,
        "the state clear accepts a null handle for the caller"
    );
    assert_eq!(got(8), 0xAA, "the state clear leaves the value");
    // Step 3.
    assert_eq!(got(9), pdPASS as u32, "the indexed state clear returns pdPASS");
    assert_eq!(got(10), pdFALSE as u32, "the indexed wait finds nothing pending");
    assert_eq!(got(11), 2, "the indexed wait blocks for its timeout");
    assert_eq!(got(12), 0xFF, "the indexed value clear returns the previous value");
    assert_eq!(got(13), 0xF0, "the indexed value clear leaves the selected bits clear");
    if LAST != 0 {
        assert_eq!(got(14), 0x33, "index 0 keeps its value");
        assert_eq!(got(15), pdTRUE as u32, "index 0 keeps its pending notification");
    }
    // Abnormal inputs.
    assert_eq!(got(16), pdFAIL as u32, "an index past the array does not succeed");
    assert_eq!(got(17), 1, "an index past the array runs the assertion hook once");
    assert_eq!(got(18), 0, "an index past the array returns zero");
    assert_eq!(got(19), 1, "an index past the array runs the assertion hook once");
}
