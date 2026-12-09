//! Host verification for SRS-TASK-003, written from the requirement text and STD-TASK-003.
//!
//! @relation(SRS-TASK-003)
//!
//! SRS-TASK-003: The OxideRTOS CSCI shall apply the FreeRTOS Kernel V11.3.3 priority rule when a
//! requested task priority is greater than or equal to configMAX_PRIORITIES.
//!
//! The requirement rationale states the rule: the call traps when configASSERT is enabled and otherwise
//! uses configMAX_PRIORITIES minus one. The host selects the assert configuration with `set_asserts`.

use core::cell::UnsafeCell;
use core::ffi::c_void;
use oxide_rtos::*;

const CEILING: u32 = configMAX_PRIORITIES as u32;

struct Store {
    tcb: UnsafeCell<StaticTask_t>,
    stack: UnsafeCell<[StackType_t; 512]>,
}

// SAFETY: the kernel test lock serializes every use of this storage.
unsafe impl Sync for Store {}

static STORE: Store = Store {
    tcb: UnsafeCell::new(StaticTask_t { bytes: [0; 768] }),
    stack: UnsafeCell::new([0; 512]),
};

extern "C" fn idle_body(_arg: *mut c_void) {}

fn create(priority: u32) -> TaskHandle_t {
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(
            Some(idle_body),
            c"prio".as_ptr(),
            512,
            core::ptr::null_mut(),
            priority,
            &mut handle
        ),
        pdPASS
    );
    handle
}

#[test]
fn ceiling_priority_with_asserts_enabled_calls_the_assertion_hook() {
    let _guard = test_lock();
    set_asserts(true);
    let before = ASSERT_HITS.load(core::sync::atomic::Ordering::SeqCst);
    let _ = create(CEILING);
    assert_eq!(ASSERT_HITS.load(core::sync::atomic::Ordering::SeqCst), before + 1);
}

#[test]
fn ceiling_priority_with_asserts_disabled_uses_max_minus_one() {
    let _guard = test_lock();
    set_asserts(false);
    let before = ASSERT_HITS.load(core::sync::atomic::Ordering::SeqCst);
    let handle = create(CEILING);
    assert_eq!(uxTaskPriorityGet(handle), CEILING - 1);
    let handle = create(CEILING + 25);
    assert_eq!(uxTaskPriorityGet(handle), CEILING - 1);
    assert_eq!(ASSERT_HITS.load(core::sync::atomic::Ordering::SeqCst), before);
}

#[test]
fn static_creation_follows_the_same_rule() {
    let _guard = test_lock();
    set_asserts(false);
    let handle = xTaskCreateStatic(
        Some(idle_body),
        c"prio-s".as_ptr(),
        512,
        core::ptr::null_mut(),
        CEILING,
        STORE.stack.get().cast(),
        STORE.tcb.get(),
    );
    assert!(!handle.is_null());
    assert_eq!(uxTaskPriorityGet(handle), CEILING - 1);
}

#[test]
fn highest_legal_priority_is_kept_without_an_assertion() {
    let _guard = test_lock();
    set_asserts(true);
    let before = ASSERT_HITS.load(core::sync::atomic::Ordering::SeqCst);
    let handle = create(CEILING - 1);
    assert_eq!(uxTaskPriorityGet(handle), CEILING - 1);
    assert_eq!(ASSERT_HITS.load(core::sync::atomic::Ordering::SeqCst), before);
}
