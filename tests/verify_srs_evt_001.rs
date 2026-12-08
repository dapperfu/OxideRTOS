//! Host verification of event-group creation, written from the requirement text and STD-EVT-001.
//!
//! @relation(SRS-EVT-001)

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, test_lock, vTaskEndScheduler, vTaskStartScheduler, xEventGroupClearBits, xEventGroupCreate,
    xEventGroupCreateStatic, xEventGroupSetBits, xPortGetFreeHeapSize, xTaskCreate, StaticEventGroup_t,
    MALLOC_FAIL_HITS,
};

static mut STORE_A: StaticEventGroup_t = StaticEventGroup_t { bytes: [0; 256] };
static mut STORE_B: StaticEventGroup_t = StaticEventGroup_t { bytes: [0; 256] };

static TASK_DYNAMIC_OK: AtomicBool = AtomicBool::new(false);
static TASK_STATIC_OK: AtomicBool = AtomicBool::new(false);
static TASK_STATIC_HEAP_DELTA: AtomicU32 = AtomicU32::new(u32::MAX);
static TASK_HOOK_DELTA: AtomicU32 = AtomicU32::new(u32::MAX);

extern "C" fn creator(_arg: *mut c_void) {
    let dynamic = xEventGroupCreate();
    TASK_DYNAMIC_OK.store(
        !dynamic.is_null() && xEventGroupSetBits(dynamic, 0x2) & 0x2 == 0x2,
        Ordering::SeqCst,
    );
    let hooks = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    let heap = xPortGetFreeHeapSize();
    let fixed = xEventGroupCreateStatic(core::ptr::addr_of_mut!(STORE_B));
    TASK_STATIC_HEAP_DELTA.store((heap - xPortGetFreeHeapSize()) as u32, Ordering::SeqCst);
    TASK_HOOK_DELTA.store(MALLOC_FAIL_HITS.load(Ordering::SeqCst) - hooks, Ordering::SeqCst);
    TASK_STATIC_OK.store(
        !fixed.is_null() && xEventGroupSetBits(fixed, 0x4) & 0x4 == 0x4,
        Ordering::SeqCst,
    );
    vTaskEndScheduler();
}

#[test]
fn both_creation_services_return_a_usable_handle_before_the_scheduler() {
    let _guard = test_lock();
    let dynamic = xEventGroupCreate();
    assert!(!dynamic.is_null(), "xEventGroupCreate returns a non-null handle");
    assert_eq!(xEventGroupClearBits(dynamic, 0), 0, "a new group has no bits set");

    let hooks = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    let heap = xPortGetFreeHeapSize();
    let fixed = xEventGroupCreateStatic(core::ptr::addr_of_mut!(STORE_A));
    assert!(!fixed.is_null(), "xEventGroupCreateStatic returns a non-null handle");
    assert_eq!(xPortGetFreeHeapSize(), heap, "static creation does not use the heap");
    assert_eq!(
        MALLOC_FAIL_HITS.load(Ordering::SeqCst),
        hooks,
        "static creation does not run the malloc-failed hook"
    );
    assert_ne!(dynamic, fixed);
    assert_eq!(xEventGroupClearBits(fixed, 0), 0, "a new static group has no bits set");

    // Each handle names its own group.
    assert_eq!(xEventGroupSetBits(dynamic, 0x1) & 0x1, 0x1);
    assert_eq!(xEventGroupClearBits(fixed, 0), 0);
}

#[test]
fn both_creation_services_work_in_task_context() {
    let _guard = test_lock();
    let code = xTaskCreate(
        Some(creator),
        c"evt".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert!(
        TASK_DYNAMIC_OK.load(Ordering::SeqCst),
        "xEventGroupCreate in task context"
    );
    assert!(
        TASK_STATIC_OK.load(Ordering::SeqCst),
        "xEventGroupCreateStatic in task context"
    );
    assert_eq!(
        TASK_STATIC_HEAP_DELTA.load(Ordering::SeqCst),
        0,
        "static creation does not use the heap"
    );
    assert_eq!(
        TASK_HOOK_DELTA.load(Ordering::SeqCst),
        0,
        "static creation does not run the malloc-failed hook"
    );
}
