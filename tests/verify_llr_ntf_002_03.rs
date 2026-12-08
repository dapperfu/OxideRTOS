//! Host verification of the eIncrement notify action, written from the requirement text and STD-NTF-002-03.
//!
//! @relation(LLR-NTF-002-03)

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
static PENDING_TWICE: AtomicU32 = AtomicU32::new(0);
static WRAP: AtomicU32 = AtomicU32::new(1);

extern "C" fn waiter(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    let mut value = 0u32;
    // Preparation: a notification value of 7 with no notification pending.
    let _ = xTaskGenericNotify(me, 0, 7, eNotifyAction::eSetValueWithOverwrite, core::ptr::null_mut());
    let _ = xTaskNotifyWait(0, 0, &mut value, 0);
    // Nominal: block, then the lower task notifies with eIncrement.
    WAIT.store(xTaskNotifyWait(0, 0, &mut value, portMAX_DELAY), Ordering::SeqCst);
    VALUE.store(value, Ordering::SeqCst);
    // Two increments before a wait each add one.
    let _ = xTaskGenericNotify(me, 0, 0, eNotifyAction::eIncrement, core::ptr::null_mut());
    let _ = xTaskGenericNotify(me, 0, 0, eNotifyAction::eIncrement, core::ptr::null_mut());
    let _ = xTaskNotifyWait(0, 0, &mut value, 0);
    PENDING_TWICE.store(value, Ordering::SeqCst);
    // Boundary: one added to the largest 32-bit value wraps to zero in the reference arithmetic.
    let _ = xTaskGenericNotify(
        me,
        0,
        u32::MAX,
        eNotifyAction::eSetValueWithOverwrite,
        core::ptr::null_mut(),
    );
    let _ = xTaskNotifyWait(0, 0, &mut value, 0);
    let _ = xTaskGenericNotify(me, 0, 0, eNotifyAction::eIncrement, core::ptr::null_mut());
    let _ = xTaskNotifyWait(0, 0, &mut value, 0);
    WRAP.store(value, Ordering::SeqCst);
    // Let the notifier record its return code and end the run.
    vTaskDelay(portMAX_DELAY);
}

extern "C" fn notifier(_arg: *mut c_void) {
    let task = WAITER.load(Ordering::SeqCst) as TaskHandle_t;
    // The value argument is not used by eIncrement.
    NOTIFY.store(
        xTaskGenericNotify(task, 0, 100, eNotifyAction::eIncrement, core::ptr::null_mut()),
        Ordering::SeqCst,
    );
    vTaskEndScheduler();
}

#[test]
fn increment_adds_one() {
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
    assert_eq!(NOTIFY.load(Ordering::SeqCst), pdPASS, "eIncrement returns pdPASS");
    assert_eq!(WAIT.load(Ordering::SeqCst), pdTRUE);
    assert_eq!(VALUE.load(Ordering::SeqCst), 8, "7 plus one is 8");
    assert_eq!(PENDING_TWICE.load(Ordering::SeqCst), 10, "two increments add two");
    assert_eq!(WRAP.load(Ordering::SeqCst), 0, "0xFFFFFFFF plus one wraps to 0");
}
