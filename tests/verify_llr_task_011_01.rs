//! Host verification for LLR-TASK-011-01, written from the requirement text and STD-TASK-011-01.
//!
//! @relation(LLR-TASK-011-01)
//!
//! LLR-TASK-011-01: The OxideRTOS CSCI shall return the stack high-water mark from
//! uxTaskGetStackHighWaterMark with the meaning the FreeRTOS Kernel V11.3.3 reference gives that name.
//!
//! The reference meaning is the least free stack space, in words, since the task started.

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

const DEPTH: u32 = 2048;

static SELF: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static BY_NULL: AtomicU32 = AtomicU32::new(0);
static BY_HANDLE: AtomicU32 = AtomicU32::new(0);
static BEFORE_DEEP: AtomicU32 = AtomicU32::new(0);
static AFTER_DEEP: AtomicU32 = AtomicU32::new(0);
static LATER: AtomicU32 = AtomicU32::new(0);
static FROM_OTHER: AtomicU32 = AtomicU32::new(0);

#[inline(never)]
fn deep_call() -> u32 {
    let mut scratch = [0u32; 600];
    for (index, slot) in scratch.iter_mut().enumerate() {
        unsafe { core::ptr::write_volatile(slot, index as u32) };
    }
    core::hint::black_box(&scratch).iter().sum()
}

#[inline(never)]
fn shallow_call() -> u32 {
    core::hint::black_box(3u32) + 4
}

extern "C" fn measured(_arg: *mut c_void) {
    core::hint::black_box(shallow_call());
    BY_NULL.store(uxTaskGetStackHighWaterMark(core::ptr::null_mut()), SeqCst);
    BY_HANDLE.store(uxTaskGetStackHighWaterMark(SELF.load(SeqCst)), SeqCst);
    BEFORE_DEEP.store(uxTaskGetStackHighWaterMark(core::ptr::null_mut()), SeqCst);
    core::hint::black_box(deep_call());
    AFTER_DEEP.store(uxTaskGetStackHighWaterMark(core::ptr::null_mut()), SeqCst);
    // The mark is the least free space ever, so returning from the deep call does not raise it.
    core::hint::black_box(shallow_call());
    LATER.store(uxTaskGetStackHighWaterMark(core::ptr::null_mut()), SeqCst);
    vTaskDelay(portMAX_DELAY);
}

extern "C" fn other(_arg: *mut c_void) {
    vTaskDelay(3);
    FROM_OTHER.store(uxTaskGetStackHighWaterMark(SELF.load(SeqCst)), SeqCst);
    vTaskEndScheduler();
}

#[test]
fn high_water_mark_is_inside_the_stack_and_never_rises() {
    let _guard = test_lock();
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(
            Some(measured),
            c"hwm".as_ptr(),
            DEPTH,
            core::ptr::null_mut(),
            2,
            &mut handle
        ),
        pdPASS
    );
    SELF.store(handle, SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(other),
            c"other".as_ptr(),
            1024,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    let by_null = BY_NULL.load(SeqCst);
    assert!(by_null > 0 && by_null < DEPTH, "mark {by_null} outside 1..{DEPTH}");
    assert_eq!(BY_HANDLE.load(SeqCst), by_null);
    let before = BEFORE_DEEP.load(SeqCst);
    let after = AFTER_DEEP.load(SeqCst);
    assert!(
        after > 0 && after < before,
        "deep call did not lower the mark: {before} -> {after}"
    );
    // The 600-word local array uses at least that many more words.
    assert!(before - after >= 600);
    assert_eq!(LATER.load(SeqCst), after);
    // Another task reading the blocked task by handle sees the same least value.
    assert_eq!(FROM_OTHER.load(SeqCst), after);
}
