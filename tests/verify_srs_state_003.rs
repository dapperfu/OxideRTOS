//! Host verification for SRS-STATE-003, written from the requirement text and STD-STATE-003.
//!
//! @relation(SRS-STATE-003)
//!
//! SRS-STATE-003: The OxideRTOS CSCI shall accept a blocking kernel service only from Task Context.
//!
//! STD-STATE-003 defines the evidence: from a task the call blocks for its timeout, and from an
//! interrupt the call runs the assertion hook and does not block. The rationale adds the scheduler
//! suspended state, which the reference also forbids.

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static QUEUE: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static VALUES: [AtomicU32; 8] = [const { AtomicU32::new(u32::MAX) }; 8];
static CODE: AtomicI32 = AtomicI32::new(-9);
static SUSPENDED_CODE: AtomicI32 = AtomicI32::new(-9);

fn clear() {
    for slot in &VALUES {
        slot.store(u32::MAX, SeqCst);
    }
    CODE.store(-9, SeqCst);
    SUSPENDED_CODE.store(-9, SeqCst);
}

extern "C" fn task_blocks(_arg: *mut c_void) {
    let mut item = 0u32;
    let before = xTaskGetTickCount();
    CODE.store(xQueueReceive(QUEUE.load(SeqCst), (&raw mut item).cast(), 5), SeqCst);
    VALUES[0].store(xTaskGetTickCount() - before, SeqCst);
    vTaskEndScheduler();
}

#[test]
fn blocking_call_from_a_task_blocks_for_the_timeout() {
    let _guard = test_lock();
    clear();
    QUEUE.store(xQueueCreate(1, 4), SeqCst);
    let asserts = ASSERT_HITS.load(SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(task_blocks),
            c"task".as_ptr(),
            1024,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(VALUES[0].load(SeqCst), 5);
    assert_eq!(CODE.load(SeqCst), errQUEUE_EMPTY);
    assert_eq!(ASSERT_HITS.load(SeqCst), asserts);
}

extern "C" fn interrupt_delays(_arg: *mut c_void) {
    let before_tick = xTaskGetTickCount();
    let before = ASSERT_HITS.load(SeqCst);
    vPortSimulateInterruptEnter();
    vTaskDelay(5);
    VALUES[0].store(ASSERT_HITS.load(SeqCst) - before, SeqCst);
    VALUES[1].store(xTaskGetTickCount() - before_tick, SeqCst);
    vPortSimulateInterruptExit();
    vTaskEndScheduler();
}

#[test]
fn blocking_call_from_an_interrupt_asserts_and_does_not_block() {
    let _guard = test_lock();
    clear();
    assert_eq!(
        xTaskCreate(
            Some(interrupt_delays),
            c"isr".as_ptr(),
            1024,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(VALUES[0].load(SeqCst), 1);
    assert_eq!(VALUES[1].load(SeqCst), 0);
}

extern "C" fn suspended_blocks(_arg: *mut c_void) {
    let mut item = 0u32;
    vTaskSuspendAll();
    let before = ASSERT_HITS.load(SeqCst);
    vTaskDelay(5);
    VALUES[0].store(ASSERT_HITS.load(SeqCst) - before, SeqCst);
    let before = ASSERT_HITS.load(SeqCst);
    SUSPENDED_CODE.store(xQueueReceive(QUEUE.load(SeqCst), (&raw mut item).cast(), 5), SeqCst);
    VALUES[1].store(ASSERT_HITS.load(SeqCst) - before, SeqCst);
    let _ = xTaskResumeAll();
    // No time passed while the calls were refused.
    VALUES[2].store(xTaskGetTickCount(), SeqCst);
    vTaskEndScheduler();
}

#[test]
fn blocking_calls_while_the_scheduler_is_suspended_assert_and_do_not_block() {
    let _guard = test_lock();
    clear();
    QUEUE.store(xQueueCreate(1, 4), SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(suspended_blocks),
            c"susp".as_ptr(),
            1024,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(VALUES[0].load(SeqCst), 1);
    assert_eq!(VALUES[1].load(SeqCst), 1);
    assert_eq!(SUSPENDED_CODE.load(SeqCst), errQUEUE_EMPTY);
    assert_eq!(VALUES[2].load(SeqCst), 0);
}
