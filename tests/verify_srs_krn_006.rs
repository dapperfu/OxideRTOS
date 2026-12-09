//! Host verification for SRS-KRN-006, written from the requirement text and STD-KRN-006-01 through
//! STD-KRN-006-05.
//!
//! @relation(SRS-KRN-006)
//!
//! SRS-KRN-006: When the matching FreeRTOSConfig.h macro enables it, the OxideRTOS CSCI shall call the
//! stack-overflow hook, the idle hook, the tick hook, the malloc-failed hook, and the assertion hook under
//! the conditions the FreeRTOS Kernel V11.3.3 reference gives for that hook.
//!
//! The host image enables all five hooks. Each hook-call count is that hook's pin.

use core::cell::UnsafeCell;
use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

const DEPTH: usize = 1024;

struct Store {
    tcb: UnsafeCell<StaticTask_t>,
    stack: UnsafeCell<[StackType_t; DEPTH]>,
}

// SAFETY: the kernel test lock serializes every use of this storage.
unsafe impl Sync for Store {}

static STORE: Store = Store {
    tcb: UnsafeCell::new(StaticTask_t { bytes: [0; 768] }),
    stack: UnsafeCell::new([0; DEPTH]),
};

static DELTAS: [AtomicU32; 5] = [const { AtomicU32::new(u32::MAX) }; 5];

fn spawn(entry: extern "C" fn(*mut c_void), label: &CStr, priority: u32) -> TaskHandle_t {
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(
            Some(entry),
            label.as_ptr(),
            1024,
            core::ptr::null_mut(),
            priority,
            &mut handle
        ),
        pdPASS
    );
    handle
}

extern "C" fn quiet(_arg: *mut c_void) {}

extern "C" fn exerciser(_arg: *mut c_void) {
    // Tick hook: one call per tick.
    let before = TICK_HITS.load(SeqCst);
    for _ in 0..3 {
        xPortSysTickHandler();
    }
    DELTAS[0].store(TICK_HITS.load(SeqCst) - before, SeqCst);
    // Idle hook: runs while every application task is blocked.
    let before = IDLE_HITS.load(SeqCst);
    vTaskDelay(3);
    DELTAS[1].store(u32::from(IDLE_HITS.load(SeqCst) > before), SeqCst);
    // Assertion hook: a priority equal to configMAX_PRIORITIES.
    let before = ASSERT_HITS.load(SeqCst);
    let _ = xTaskCreate(
        Some(quiet),
        c"ceiling".as_ptr(),
        256,
        core::ptr::null_mut(),
        configMAX_PRIORITIES as u32,
        core::ptr::null_mut(),
    );
    DELTAS[3].store(ASSERT_HITS.load(SeqCst) - before, SeqCst);
    // Malloc-failed hook: allocate until the heap is exhausted; only the failing call runs the hook.
    let before = MALLOC_FAIL_HITS.load(SeqCst);
    let mut held = Vec::new();
    loop {
        let block = pvPortMalloc(1024);
        if block.is_null() {
            break;
        }
        held.push(block);
    }
    DELTAS[2].store(MALLOC_FAIL_HITS.load(SeqCst) - before, SeqCst);
    for block in held {
        vPortFree(block);
    }
    // Stack-overflow hook: overwrite the far end of this task's stack, then switch out and back.
    let before = OVERFLOW_HITS.load(SeqCst);
    let base = STORE.stack.get().cast::<StackType_t>();
    for word in 0..8 {
        unsafe { core::ptr::write_volatile(base.add(word), 0) };
    }
    vTaskDelay(1);
    vTaskDelay(1);
    DELTAS[4].store(u32::from(OVERFLOW_HITS.load(SeqCst) > before), SeqCst);
    vTaskEndScheduler();
}

#[test]
fn each_enabled_hook_runs_under_its_condition() {
    let _guard = test_lock();
    set_asserts(true);
    assert_eq!(configUSE_TICK_HOOK, 1);
    assert_eq!(configUSE_IDLE_HOOK, 1);
    assert_eq!(configUSE_MALLOC_FAILED_HOOK, 1);
    assert!(configCHECK_FOR_STACK_OVERFLOW >= 1);
    let handle = xTaskCreateStatic(
        Some(exerciser),
        c"hooks".as_ptr(),
        DEPTH as u32,
        core::ptr::null_mut(),
        2,
        STORE.stack.get().cast(),
        STORE.tcb.get(),
    );
    assert!(!handle.is_null());
    vTaskStartScheduler();
    let deltas: Vec<u32> = DELTAS.iter().map(|slot| slot.load(SeqCst)).collect();
    // tick, idle, malloc-failed, assertion, stack-overflow
    assert_eq!(deltas, vec![3, 1, 1, 1, 1]);
}
