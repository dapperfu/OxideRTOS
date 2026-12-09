//! Host checks written from the text of LLR-NTF-002-05.
//!
//! @relation(LLR-NTF-002-05)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
#[allow(unused_imports)]
use oxide_rtos::{
    eNotifyAction, pdFAIL, pdPASS, test_lock, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate, xTaskGenericNotify,
    xTaskGetCurrentTaskHandle, xTaskNotifyStateClear, xTaskNotifyWait, BaseType_t, TaskHandle_t,
};

/// Bit set of failed steps. Zero means every step matched the expected result.
static FAILED: AtomicU32 = AtomicU32::new(u32::MAX);

fn notify(task: TaskHandle_t, value: u32, action: eNotifyAction) -> BaseType_t {
    xTaskGenericNotify(task, 0, value, action, core::ptr::null_mut())
}

/// Set the value without leaving a notification pending.
fn preset(task: TaskHandle_t, value: u32) {
    assert_eq!(notify(task, value, eNotifyAction::eSetValueWithOverwrite), pdPASS);
    assert_eq!(xTaskNotifyStateClear(task), pdPASS);
}

/// Read the value through a wait that must not block.
fn take_value() -> Option<u32> {
    let mut value = 0u32;
    (xTaskNotifyWait(0, 0, &mut value, 0) == pdPASS).then_some(value)
}

extern "C" fn body(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    let mut failed = 0u32;
    let mut check = |step: u32, ok: bool| {
        if !ok {
            failed |= 1 << step;
        }
    };
    preset(me, 0);
    check(0, notify(me, 3, eNotifyAction::eSetValueWithoutOverwrite) == pdPASS);
    check(1, notify(me, 6, eNotifyAction::eSetValueWithoutOverwrite) == pdFAIL);
    check(2, take_value() == Some(3));
    FAILED.store(failed, Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn action_matches_the_requirement() {
    let _guard = test_lock();
    FAILED.store(u32::MAX, Ordering::SeqCst);
    let code = xTaskCreate(
        Some(body),
        c"ntf".as_ptr(),
        4096,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(FAILED.load(Ordering::SeqCst), 0);
}
