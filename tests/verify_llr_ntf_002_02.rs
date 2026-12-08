//! Host verification of the eSetBits notify action, written from the requirement text and STD-NTF-002-02.
//!
//! @relation(LLR-NTF-002-02)

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    eNotifyAction, pdPASS, pdTRUE, portMAX_DELAY, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler,
    xTaskCreate, xTaskGenericNotify, xTaskGetCurrentTaskHandle, xTaskNotifyWait, TaskHandle_t,
};

static WAITER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static NOTIFY: AtomicI32 = AtomicI32::new(-1);
static WAIT: AtomicI32 = AtomicI32::new(-1);
static VALUE: AtomicU32 = AtomicU32::new(0);
static SAME_BITS: AtomicU32 = AtomicU32::new(0);
static TOP_BIT: AtomicU32 = AtomicU32::new(0);
static TOP_CODE: AtomicI32 = AtomicI32::new(-1);

extern "C" fn waiter(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    let mut value = 0u32;
    // Preparation: a notification value of 0x1 with no notification pending.
    let _ = xTaskGenericNotify(me, 0, 0x1, eNotifyAction::eSetValueWithOverwrite, core::ptr::null_mut());
    let _ = xTaskNotifyWait(0, 0, &mut value, 0);
    // Nominal: block, then the lower task notifies with eSetBits 0x4.
    WAIT.store(xTaskNotifyWait(0, 0, &mut value, portMAX_DELAY), Ordering::SeqCst);
    VALUE.store(value, Ordering::SeqCst);
    // Boundary: setting a bit that is already set leaves the value 0x5.
    let _ = xTaskGenericNotify(me, 0, 0x4, eNotifyAction::eSetBits, core::ptr::null_mut());
    let _ = xTaskNotifyWait(0, 0, &mut value, 0);
    SAME_BITS.store(value, Ordering::SeqCst);
    // Boundary: the most significant bit of the 32-bit value.
    TOP_CODE.store(
        xTaskGenericNotify(me, 0, 0x8000_0000, eNotifyAction::eSetBits, core::ptr::null_mut()),
        Ordering::SeqCst,
    );
    let _ = xTaskNotifyWait(0, 0, &mut value, 0);
    TOP_BIT.store(value, Ordering::SeqCst);
    // Let the notifier record its return code and end the run.
    vTaskDelay(portMAX_DELAY);
}

extern "C" fn notifier(_arg: *mut c_void) {
    let task = WAITER.load(Ordering::SeqCst) as TaskHandle_t;
    NOTIFY.store(
        xTaskGenericNotify(task, 0, 0x4, eNotifyAction::eSetBits, core::ptr::null_mut()),
        Ordering::SeqCst,
    );
    vTaskEndScheduler();
}

#[test]
fn set_bits_ors_into_the_value() {
    let _guard = test_lock();
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(Some(waiter), c"w".as_ptr(), 2048, core::ptr::null_mut(), 2, &mut handle),
        pdPASS
    );
    WAITER.store(handle, Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(notifier),
            c"n".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(NOTIFY.load(Ordering::SeqCst), pdPASS, "eSetBits returns pdPASS");
    assert_eq!(
        WAIT.load(Ordering::SeqCst),
        pdTRUE,
        "the waiter receives the notification"
    );
    assert_eq!(VALUE.load(Ordering::SeqCst), 0x5, "0x1 with bits 0x4 set is 0x5");
    assert_eq!(SAME_BITS.load(Ordering::SeqCst), 0x5, "setting a set bit keeps 0x5");
    assert_eq!(TOP_CODE.load(Ordering::SeqCst), pdPASS);
    assert_eq!(TOP_BIT.load(Ordering::SeqCst), 0x8000_0005, "bit 31 is set");
}
