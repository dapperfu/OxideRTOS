//! Host verification of xEventGroupWaitBits, written from the requirement text and STD-EVT-002.
//!
//! @relation(SRS-EVT-002)

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    pdFALSE, pdPASS, pdTRUE, portMAX_DELAY, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler,
    xEventGroupClearBits, xEventGroupCreate, xEventGroupSetBits, xEventGroupWaitBits, xTaskCreate, xTaskGetTickCount,
    EventGroupHandle_t,
};

static GROUP: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static STEP: AtomicU32 = AtomicU32::new(0);
static R: [AtomicU32; 16] = [const { AtomicU32::new(u32::MAX) }; 16];

fn group() -> EventGroupHandle_t {
    GROUP.load(Ordering::SeqCst) as EventGroupHandle_t
}

extern "C" fn waiter(_arg: *mut c_void) {
    let g = group();
    // All-bits wait for 0x3: blocks until both bits are set.
    R[0].store(
        xEventGroupWaitBits(g, 0x3, pdFALSE, pdTRUE, portMAX_DELAY),
        Ordering::SeqCst,
    );
    R[1].store(STEP.load(Ordering::SeqCst), Ordering::SeqCst);
    let _ = xEventGroupClearBits(g, 0x3);
    // Any-bit wait for 0x3: returns when one bit is set.
    R[2].store(
        xEventGroupWaitBits(g, 0x3, pdFALSE, pdFALSE, portMAX_DELAY),
        Ordering::SeqCst,
    );
    R[3].store(STEP.load(Ordering::SeqCst), Ordering::SeqCst);
    let _ = xEventGroupClearBits(g, 0x3);
    // Clear-on-exit wait for 0x4: the waited bits read back clear, other bits remain.
    R[4].store(
        xEventGroupWaitBits(g, 0x4, pdTRUE, pdFALSE, portMAX_DELAY),
        Ordering::SeqCst,
    );
    R[5].store(xEventGroupClearBits(g, 0), Ordering::SeqCst);
    // Timeout of 5 ticks: returns the bits then set and does not clear them.
    let start = xTaskGetTickCount();
    R[6].store(xEventGroupWaitBits(g, 0x20, pdTRUE, pdFALSE, 5), Ordering::SeqCst);
    R[7].store(xTaskGetTickCount().wrapping_sub(start), Ordering::SeqCst);
    R[8].store(xEventGroupClearBits(g, 0), Ordering::SeqCst);
    // Boundary: a condition already met returns without blocking.
    let start = xTaskGetTickCount();
    R[9].store(xEventGroupWaitBits(g, 0x8, pdFALSE, pdTRUE, 5), Ordering::SeqCst);
    R[10].store(xTaskGetTickCount().wrapping_sub(start), Ordering::SeqCst);
    // Boundary: one of two bits does not meet an all-bits wait.
    let start = xTaskGetTickCount();
    R[11].store(xEventGroupWaitBits(g, 0x18, pdTRUE, pdTRUE, 2), Ordering::SeqCst);
    R[12].store(xTaskGetTickCount().wrapping_sub(start), Ordering::SeqCst);
    R[13].store(xEventGroupClearBits(g, 0), Ordering::SeqCst);
    // Clear-on-exit on an all-bits wait already met clears only the waited bits.
    let _ = xEventGroupSetBits(g, 0x10);
    R[14].store(xEventGroupWaitBits(g, 0x18, pdTRUE, pdTRUE, 0), Ordering::SeqCst);
    R[15].store(xEventGroupClearBits(g, 0), Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn setter(_arg: *mut c_void) {
    let g = group();
    STEP.store(1, Ordering::SeqCst);
    let _ = xEventGroupSetBits(g, 0x1);
    STEP.store(2, Ordering::SeqCst);
    let _ = xEventGroupSetBits(g, 0x2);
    STEP.store(3, Ordering::SeqCst);
    let _ = xEventGroupSetBits(g, 0x2);
    STEP.store(4, Ordering::SeqCst);
    let _ = xEventGroupSetBits(g, 0x4 | 0x8);
    vTaskDelay(portMAX_DELAY);
}

#[test]
fn wait_meets_the_condition_clear_and_timeout() {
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
    let r: Vec<u32> = R.iter().map(|v| v.load(Ordering::SeqCst)).collect();
    assert_eq!(r[0] & 0x3, 0x3, "the all-bits wait returns with both bits");
    assert_eq!(r[1], 2, "the all-bits wait blocked until the second bit was set");
    assert_eq!(r[2] & 0x3, 0x2, "the any-bit wait returns with the one bit set");
    assert_eq!(r[3], 3, "the any-bit wait returned on the first set");
    assert_eq!(
        r[4] & 0xC,
        0xC,
        "the clear-on-exit wait returns the bits before the clear"
    );
    assert_eq!(
        r[5], 0x8,
        "after a clear-on-exit wait, bit 0x4 reads back clear and 0x8 remains"
    );
    assert_eq!(r[6], 0x8, "the timeout returns the bits then set");
    assert_eq!(r[7], 5, "the timeout lasts 5 ticks");
    assert_eq!(r[8], 0x8, "a timeout does not clear bits");
    assert_eq!(r[9], 0x8, "a met condition returns the bits");
    assert_eq!(r[10], 0, "a met condition does not block");
    assert_eq!(
        r[11], 0x8,
        "a partly met all-bits wait times out with the bits then set"
    );
    assert_eq!(r[12], 2, "the partly met all-bits wait lasts 2 ticks");
    assert_eq!(r[13], 0x8, "the partly met wait does not clear bits");
    assert_eq!(r[14], 0x18, "the met all-bits wait returns the bits before the clear");
    assert_eq!(
        r[15], 0,
        "only the waited bits are cleared, and those were all the bits set"
    );
}
