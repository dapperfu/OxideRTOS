//! Host verification of the event bit width, written from the requirement text and STD-EVT-005.
//!
//! The host build has configUSE_16_BIT_TICKS equal to 0, so this file checks the 24-bit width. The 8-bit width needs
//! an alternate image with configUSE_16_BIT_TICKS equal to 1.
//!
//! @relation(SRS-EVT-005)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{
    configUSE_16_BIT_TICKS, pdFALSE, pdPASS, pdTRUE, test_lock, vTaskEndScheduler, vTaskStartScheduler,
    xEventGroupClearBits, xEventGroupCreate, xEventGroupSetBits, xEventGroupWaitBits, xTaskCreate, ASSERT_HITS,
};

const TOP_APP_BIT: u32 = 1 << 23;
const FIRST_KERNEL_BIT: u32 = 1 << 24;

static R: [AtomicU32; 8] = [const { AtomicU32::new(u32::MAX) }; 8];

extern "C" fn worker(_arg: *mut c_void) {
    let g = xEventGroupCreate();
    // Bit 23 is an application bit: set and wait on it.
    R[0].store(xEventGroupSetBits(g, TOP_APP_BIT), Ordering::SeqCst);
    R[1].store(xEventGroupWaitBits(g, TOP_APP_BIT, pdTRUE, pdTRUE, 0), Ordering::SeqCst);
    R[2].store(xEventGroupClearBits(g, 0), Ordering::SeqCst);
    // Every one of the 24 application bits can be set.
    R[3].store(xEventGroupSetBits(g, 0x00FF_FFFF), Ordering::SeqCst);
    let _ = xEventGroupClearBits(g, 0x00FF_FFFF);
    // Bit 24 is not an application bit: the set is rejected or runs the assertion hook.
    let before = ASSERT_HITS.load(Ordering::SeqCst);
    let _ = xEventGroupSetBits(g, FIRST_KERNEL_BIT);
    R[4].store(ASSERT_HITS.load(Ordering::SeqCst) - before, Ordering::SeqCst);
    R[5].store(xEventGroupClearBits(g, 0), Ordering::SeqCst);
    let before = ASSERT_HITS.load(Ordering::SeqCst);
    R[6].store(
        xEventGroupWaitBits(g, FIRST_KERNEL_BIT, pdFALSE, pdFALSE, 0),
        Ordering::SeqCst,
    );
    R[7].store(ASSERT_HITS.load(Ordering::SeqCst) - before, Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn twenty_four_application_bits_with_a_32_bit_tick() {
    assert_eq!(
        configUSE_16_BIT_TICKS, 0,
        "this host build is the 32-bit tick configuration"
    );
    let _guard = test_lock();
    let code = xTaskCreate(
        Some(worker),
        c"w".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    let r: Vec<u32> = R.iter().map(|v| v.load(Ordering::SeqCst)).collect();
    assert_eq!(r[0] & TOP_APP_BIT, TOP_APP_BIT, "bit 23 can be set");
    assert_eq!(r[1] & TOP_APP_BIT, TOP_APP_BIT, "a wait on bit 23 is met");
    assert_eq!(r[2], 0, "bit 23 is cleared on exit");
    assert_eq!(r[3] & 0x00FF_FFFF, 0x00FF_FFFF, "bits 0 to 23 can all be set");
    assert!(
        r[4] > 0 || r[5] & FIRST_KERNEL_BIT == 0,
        "a set of bit 24 runs the assertion hook or is rejected (hook runs {}, bits {:#x})",
        r[4],
        r[5]
    );
    assert!(
        r[7] > 0 || r[6] & FIRST_KERNEL_BIT == 0,
        "a wait on bit 24 runs the assertion hook or is not met (hook runs {}, bits {:#x})",
        r[7],
        r[6]
    );
}
