//! Host checks written from the text of SRS-NTF-001.
//!
//! @relation(SRS-NTF-001)

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use oxide_rtos::{
    configTASK_NOTIFICATION_ARRAY_ENTRIES, eNotifyAction, pdFAIL, pdPASS, test_lock, ulTaskGenericNotifyTake,
    ulTaskGenericNotifyValueClear, vPortSimulateInterruptEnter, vPortSimulateInterruptExit, vTaskEndScheduler,
    vTaskStartScheduler, xTaskCreate, xTaskGenericNotify, xTaskGenericNotifyFromISR, xTaskGenericNotifyStateClear,
    xTaskGenericNotifyWait, xTaskGetCurrentTaskHandle, TaskHandle_t, ASSERT_HITS,
};

const N: u32 = configTASK_NOTIFICATION_ARRAY_ENTRIES as u32;

static FIRST: AtomicI32 = AtomicI32::new(-1);
static LAST: AtomicI32 = AtomicI32::new(-1);
static OUTSIDE: AtomicI32 = AtomicI32::new(-1);
static OUTSIDE_ASSERTS: AtomicU32 = AtomicU32::new(0);

fn asserts() -> u32 {
    ASSERT_HITS.load(Ordering::SeqCst)
}

extern "C" fn notifier(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    let action = eNotifyAction::eSetValueWithOverwrite;
    FIRST.store(
        xTaskGenericNotify(me, 0, 1, action, core::ptr::null_mut()),
        Ordering::SeqCst,
    );
    LAST.store(
        xTaskGenericNotify(me, N - 1, 2, action, core::ptr::null_mut()),
        Ordering::SeqCst,
    );
    let before = asserts();
    OUTSIDE.store(
        xTaskGenericNotify(me, N, 3, action, core::ptr::null_mut()),
        Ordering::SeqCst,
    );
    OUTSIDE_ASSERTS.store(asserts() - before, Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn indexes_zero_and_n_minus_one_succeed_and_index_n_asserts() {
    let _guard = test_lock();
    let code = xTaskCreate(
        Some(notifier),
        c"ntf".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(FIRST.load(Ordering::SeqCst), pdPASS);
    assert_eq!(LAST.load(Ordering::SeqCst), pdPASS);
    assert_eq!(OUTSIDE.load(Ordering::SeqCst), pdFAIL);
    assert_eq!(OUTSIDE_ASSERTS.load(Ordering::SeqCst), 1);
}

extern "C" fn parked(_arg: *mut c_void) {}

#[test]
fn every_indexed_service_asserts_on_index_n() {
    let _guard = test_lock();
    let mut task: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(Some(parked), c"tgt".as_ptr(), 256, core::ptr::null_mut(), 1, &mut task),
        pdPASS
    );

    let before = asserts();
    assert_eq!(xTaskGenericNotifyStateClear(task, N), pdFAIL);
    assert_eq!(asserts(), before + 1);

    let before = asserts();
    assert_eq!(ulTaskGenericNotifyValueClear(task, N, 1), 0);
    assert_eq!(asserts(), before + 1);

    let before = asserts();
    let mut value = 0u32;
    assert_eq!(xTaskGenericNotifyWait(N, 0, 0, &mut value, 0), pdFAIL);
    assert_eq!(asserts(), before + 1);

    let before = asserts();
    assert_eq!(ulTaskGenericNotifyTake(N, pdPASS, 0), 0);
    assert_eq!(asserts(), before + 1);

    let before = asserts();
    let mut woken = 0;
    vPortSimulateInterruptEnter();
    let code = xTaskGenericNotifyFromISR(task, N, 1, eNotifyAction::eIncrement, core::ptr::null_mut(), &mut woken);
    vPortSimulateInterruptExit();
    assert_eq!(code, pdFAIL);
    assert_eq!(asserts(), before + 1);
}

#[test]
fn in_range_indexed_services_do_not_assert() {
    let _guard = test_lock();
    let mut task: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(Some(parked), c"tgt".as_ptr(), 256, core::ptr::null_mut(), 1, &mut task),
        pdPASS
    );
    let before = asserts();
    for index in [0, N - 1] {
        assert_eq!(
            xTaskGenericNotify(task, index, 4, eNotifyAction::eSetBits, core::ptr::null_mut()),
            pdPASS
        );
        assert_eq!(xTaskGenericNotifyStateClear(task, index), pdPASS);
        assert_eq!(ulTaskGenericNotifyValueClear(task, index, 4), 4);
    }
    assert_eq!(asserts(), before);
}
