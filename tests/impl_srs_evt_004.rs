//! Host checks written from the text of SRS-EVT-004.
//!
//! @relation(SRS-EVT-004)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use oxide_rtos::{
    pdPASS, portMAX_DELAY, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler, xEventGroupCreate,
    xEventGroupSetBits, xEventGroupSync, xTaskCreate, xTaskGetTickCount, EventGroupHandle_t,
};

static GROUP: AtomicUsize = AtomicUsize::new(0);
static A_GOT: AtomicU32 = AtomicU32::new(0);
static B_GOT: AtomicU32 = AtomicU32::new(0);
static B_TICKS: AtomicU32 = AtomicU32::new(u32::MAX);
static SET_GOT: AtomicU32 = AtomicU32::new(0);
static SET_TICKS: AtomicU32 = AtomicU32::new(u32::MAX);

fn group() -> EventGroupHandle_t {
    GROUP.load(Ordering::SeqCst) as EventGroupHandle_t
}

extern "C" fn a(_arg: *mut c_void) {
    A_GOT.store(xEventGroupSync(group(), 0x1, 0x3, portMAX_DELAY), Ordering::SeqCst);
    vTaskDelay(2);
    // Bit 0x2 is already set, so this call completes the rendezvous without a wait.
    xEventGroupSetBits(group(), 0x2);
    let start = xTaskGetTickCount();
    SET_GOT.store(xEventGroupSync(group(), 0x1, 0x3, 5), Ordering::SeqCst);
    SET_TICKS.store(xTaskGetTickCount().wrapping_sub(start), Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn b(_arg: *mut c_void) {
    // Setting 0x2 wakes the higher-priority A, which runs before this call returns.
    let start = xTaskGetTickCount();
    B_GOT.store(xEventGroupSync(group(), 0x2, 0x3, 10), Ordering::SeqCst);
    B_TICKS.store(xTaskGetTickCount().wrapping_sub(start), Ordering::SeqCst);
    vTaskDelay(portMAX_DELAY);
}

#[test]
fn both_callers_complete_the_rendezvous_and_an_already_set_call_does_not_block() {
    let _guard = test_lock();
    oxide_rtos::set_preemption(true);
    let g = xEventGroupCreate();
    assert!(!g.is_null());
    GROUP.store(g as usize, Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(a),
            c"a".as_ptr(),
            2048,
            core::ptr::null_mut(),
            2,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    assert_eq!(
        xTaskCreate(
            Some(b),
            c"b".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(A_GOT.load(Ordering::SeqCst) & 0x3, 0x3);
    assert_eq!(B_GOT.load(Ordering::SeqCst) & 0x3, 0x3);
    assert_eq!(B_TICKS.load(Ordering::SeqCst), 0);
    assert_eq!(SET_GOT.load(Ordering::SeqCst) & 0x3, 0x3);
    assert_eq!(SET_TICKS.load(Ordering::SeqCst), 0);
}
