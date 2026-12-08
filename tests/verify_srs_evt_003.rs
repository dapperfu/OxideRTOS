//! Host verification of xEventGroupSetBits, xEventGroupClearBits, and the FromISR set, written from the requirement
//! text and STD-EVT-003.
//!
//! @relation(SRS-EVT-003)

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    pdFALSE, pdPASS, pdTRUE, portMAX_DELAY, test_lock, vPortSimulateInterruptEnter, vPortSimulateInterruptExit,
    vTaskDelay, vTaskEndScheduler, vTaskStartScheduler, xEventGroupClearBits, xEventGroupCreate, xEventGroupSetBits,
    xEventGroupSetBitsFromISR, xEventGroupWaitBits, xTaskCreate, BaseType_t, EventGroupHandle_t,
};

static GROUP: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static SET_RETURNED: AtomicBool = AtomicBool::new(false);
static WOKE_BEFORE_SET_RETURNED: AtomicBool = AtomicBool::new(false);
static WAIT_1: AtomicU32 = AtomicU32::new(0);
static SET_RET: AtomicU32 = AtomicU32::new(u32::MAX);
static CLEAR_RET: AtomicU32 = AtomicU32::new(u32::MAX);
static AFTER_CLEAR: AtomicU32 = AtomicU32::new(u32::MAX);
static LONE_SET: AtomicU32 = AtomicU32::new(u32::MAX);
static ISR_CODE: AtomicI32 = AtomicI32::new(-1);
static WOKE_IN_ISR: AtomicBool = AtomicBool::new(true);
static ISR_EXITED: AtomicBool = AtomicBool::new(false);
static WOKE_AFTER_ISR: AtomicBool = AtomicBool::new(false);
static WAIT_2: AtomicU32 = AtomicU32::new(0);
static DONE_2: AtomicBool = AtomicBool::new(false);

fn group() -> EventGroupHandle_t {
    GROUP.load(Ordering::SeqCst) as EventGroupHandle_t
}

extern "C" fn waiter(_arg: *mut c_void) {
    let g = group();
    WAIT_1.store(
        xEventGroupWaitBits(g, 0x1, pdFALSE, pdTRUE, portMAX_DELAY),
        Ordering::SeqCst,
    );
    WOKE_BEFORE_SET_RETURNED.store(!SET_RETURNED.load(Ordering::SeqCst), Ordering::SeqCst);
    WAIT_2.store(
        xEventGroupWaitBits(g, 0x4, pdFALSE, pdTRUE, portMAX_DELAY),
        Ordering::SeqCst,
    );
    DONE_2.store(true, Ordering::SeqCst);
    WOKE_AFTER_ISR.store(ISR_EXITED.load(Ordering::SeqCst), Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn setter(_arg: *mut c_void) {
    let g = group();
    // The set unblocks the higher-priority waiter.
    SET_RET.store(xEventGroupSetBits(g, 0x1), Ordering::SeqCst);
    SET_RETURNED.store(true, Ordering::SeqCst);
    // The clear removes those bits and returns the bits before the clear.
    CLEAR_RET.store(xEventGroupClearBits(g, 0x1), Ordering::SeqCst);
    AFTER_CLEAR.store(xEventGroupClearBits(g, 0), Ordering::SeqCst);
    // A set with no waiter for those bits returns the bits now set.
    LONE_SET.store(xEventGroupSetBits(g, 0x30), Ordering::SeqCst);
    let _ = xEventGroupClearBits(g, 0x30);
    // The FromISR set does not block, and the waiter runs after the interrupt.
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    ISR_CODE.store(xEventGroupSetBitsFromISR(g, 0x4, &mut woken), Ordering::SeqCst);
    WOKE_IN_ISR.store(DONE_2.load(Ordering::SeqCst), Ordering::SeqCst);
    ISR_EXITED.store(true, Ordering::SeqCst);
    vPortSimulateInterruptExit();
    vTaskDelay(5);
    vTaskEndScheduler();
}

#[test]
fn set_and_clear_change_the_bits_and_wake_waiters() {
    let _guard = test_lock();
    let g = xEventGroupCreate();
    assert!(!g.is_null());
    GROUP.store(g, Ordering::SeqCst);
    let code = xTaskCreate(
        Some(waiter),
        c"w".as_ptr(),
        2048,
        core::ptr::null_mut(),
        2,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    let code = xTaskCreate(
        Some(setter),
        c"s".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(WAIT_1.load(Ordering::SeqCst) & 0x1, 0x1, "the set unblocks the waiter");
    assert!(
        WOKE_BEFORE_SET_RETURNED.load(Ordering::SeqCst),
        "the higher-priority waiter runs on the set"
    );
    assert_eq!(SET_RET.load(Ordering::SeqCst) & 0x1, 0x1);
    assert_eq!(
        CLEAR_RET.load(Ordering::SeqCst),
        0x1,
        "the clear returns the bits before the clear"
    );
    assert_eq!(AFTER_CLEAR.load(Ordering::SeqCst), 0, "the clear removes those bits");
    assert_eq!(
        LONE_SET.load(Ordering::SeqCst),
        0x30,
        "the set returns the bits now set"
    );
    assert_eq!(
        ISR_CODE.load(Ordering::SeqCst),
        pdPASS,
        "the FromISR set returns pdPASS"
    );
    assert!(
        !WOKE_IN_ISR.load(Ordering::SeqCst),
        "the waiter does not run inside the interrupt"
    );
    assert!(DONE_2.load(Ordering::SeqCst), "the FromISR set wakes the waiter");
    assert!(
        WOKE_AFTER_ISR.load(Ordering::SeqCst),
        "the waiter runs after the interrupt returns"
    );
    assert_eq!(WAIT_2.load(Ordering::SeqCst) & 0x4, 0x4);
    let _ = pdTRUE;
}
