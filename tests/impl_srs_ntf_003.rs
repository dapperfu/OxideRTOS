//! Host checks written from the text of SRS-NTF-003.
//!
//! @relation(SRS-NTF-003)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{
    eNotifyAction, pdFAIL, pdPASS, test_lock, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate, xTaskGenericNotify,
    xTaskGenericNotifyWait, xTaskGetCurrentTaskHandle,
};

static PENDING_SEEN: AtomicU32 = AtomicU32::new(0);
static IDLE_SEEN: AtomicU32 = AtomicU32::new(0);
static IDLE_CODE: AtomicU32 = AtomicU32::new(0);

extern "C" fn waiter(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    xTaskGenericNotify(me, 0, 0x3C, eNotifyAction::eSetBits, core::ptr::null_mut());
    // A notification is pending, so the entry bits 0x0C are not cleared.
    let mut value = 0u32;
    if xTaskGenericNotifyWait(0, 0x0C, 0, &mut value, 6) == pdPASS {
        PENDING_SEEN.store(value, Ordering::SeqCst);
    }
    // Nothing is pending and the wait is zero: the current value is still reported.
    let mut now = 0u32;
    let code = xTaskGenericNotifyWait(0, 0, 0, &mut now, 0);
    IDLE_CODE.store(code as u32, Ordering::SeqCst);
    IDLE_SEEN.store(now, Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn entry_bits_stay_when_pending_and_a_zero_wait_reports_the_value() {
    let _guard = test_lock();
    assert_eq!(
        xTaskCreate(
            Some(waiter),
            c"w".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(PENDING_SEEN.load(Ordering::SeqCst), 0x3C);
    assert_eq!(IDLE_CODE.load(Ordering::SeqCst), pdFAIL as u32);
    assert_eq!(IDLE_SEEN.load(Ordering::SeqCst), 0x3C);
}
