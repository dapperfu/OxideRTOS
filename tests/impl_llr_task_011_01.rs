//! Host checks written from the text of LLR-TASK-011-01.
//!
//! @relation(LLR-TASK-011-01)

use core::ffi::c_void;
use core::hint::black_box;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{pdPASS, test_lock, uxTaskGetStackHighWaterMark, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate};

const DEPTH: u32 = 2048;
static MARK: AtomicU32 = AtomicU32::new(0);

#[inline(never)]
fn use_some_stack() -> u32 {
    let buffer = black_box([7u8; 256]);
    buffer.iter().map(|&byte| u32::from(byte)).sum()
}

extern "C" fn measured(_arg: *mut c_void) {
    black_box(use_some_stack());
    MARK.store(uxTaskGetStackHighWaterMark(core::ptr::null_mut()), Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn high_water_mark_is_above_zero_and_below_the_depth() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    let code = xTaskCreate(
        Some(measured),
        c"hwm".as_ptr(),
        DEPTH,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    let mark = MARK.load(Ordering::SeqCst);
    assert!(mark > 0, "mark {mark}");
    assert!(mark < DEPTH, "mark {mark}");
}
