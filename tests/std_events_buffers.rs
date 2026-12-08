//! Host development checks for event groups, stream buffers, and message buffers.
//!
//! These checks are written from the Software Test Description cases STD-EVT-* and STD-BUF-*.
//! They run on the hosted x86-64 build. They do not replace the bench procedure and they are
//! not qualification evidence. Where a case uses a pin and an analyzer capture, the checks
//! record order and tick counts in atomics instead.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    pdFALSE, pdPASS, pdTRUE, portMAX_DELAY, pvPortMalloc, test_lock, vTaskDelay, vTaskEndScheduler,
    vTaskStartScheduler, xEventGroupCreate, xEventGroupCreateStatic, xEventGroupSetBits, xEventGroupWaitBits,
    xPortGetFreeHeapSize, xTaskCreate, xTaskGetTickCount, EventGroupHandle_t, StaticEventGroup_t, TaskFunction_t,
    TaskHandle_t, MALLOC_FAIL_HITS,
};

/// Recorded values. These stand in for the pins and the stored returns of the bench cases.
static R: [AtomicU32; 12] = [const { AtomicU32::new(0) }; 12];
static GROUP: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

fn put(slot: usize, value: u32) {
    R[slot].store(value, Ordering::SeqCst);
}

fn get(slot: usize) -> u32 {
    R[slot].load(Ordering::SeqCst)
}

fn clear_records() {
    for cell in &R {
        cell.store(0, Ordering::SeqCst);
    }
}

fn spawn(entry: TaskFunction_t, label: &CStr, priority: u32) -> TaskHandle_t {
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    let code = xTaskCreate(
        entry,
        label.as_ptr(),
        2048,
        core::ptr::null_mut(),
        priority,
        &mut handle,
    );
    assert_eq!(code, pdPASS);
    handle
}

fn group() -> EventGroupHandle_t {
    GROUP.load(Ordering::SeqCst)
}

fn new_group() {
    let handle = xEventGroupCreate();
    assert!(!handle.is_null());
    GROUP.store(handle, Ordering::SeqCst);
}

fn exhaust_heap() {
    for size in [1024usize, 64, 16, 1] {
        while !pvPortMalloc(size).is_null() {}
    }
}

/// STD-EVT-001: Event group creation
/// @relation(SRS-EVT-001)
#[test]
fn std_evt_001_event_group_creation() {
    let _guard = test_lock();
    let dynamic = xEventGroupCreate();
    assert!(!dynamic.is_null());

    let mut storage = StaticEventGroup_t { bytes: [0; 256] };
    let hooks_before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    let heap_before = xPortGetFreeHeapSize();
    let fixed = xEventGroupCreateStatic(&mut storage);
    assert!(!fixed.is_null());
    assert_eq!(fixed, &mut storage as *mut StaticEventGroup_t as *mut c_void);
    assert_eq!(xPortGetFreeHeapSize(), heap_before);
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hooks_before);
    assert_ne!(dynamic, fixed);
}

/// STD-EVT-001: Event group creation
/// @relation(SRS-EVT-001)
#[test]
fn std_evt_001_failed_dynamic_creation_returns_null() {
    let _guard = test_lock();
    exhaust_heap();
    let hooks_before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    let dynamic = xEventGroupCreate();
    assert!(dynamic.is_null());
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hooks_before + 1);

    let mut storage = StaticEventGroup_t { bytes: [0; 256] };
    let fixed = xEventGroupCreateStatic(&mut storage);
    assert!(!fixed.is_null());
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hooks_before + 1);
}

extern "C" fn evt002_all_waiter(_arg: *mut c_void) {
    let got = xEventGroupWaitBits(group(), 0x3, pdFALSE, pdTRUE, portMAX_DELAY);
    put(0, got);
    put(1, 1);
}

extern "C" fn evt002_all_setter(_arg: *mut c_void) {
    put(2, get(1));
    xEventGroupSetBits(group(), 0x1);
    put(3, get(1));
    xEventGroupSetBits(group(), 0x2);
    put(4, get(1));
    vTaskEndScheduler();
}

/// STD-EVT-002: Wait for event bits
/// @relation(SRS-EVT-002)
#[test]
fn std_evt_002_all_bits_wait_blocks_until_both_bits_are_set() {
    let _guard = test_lock();
    clear_records();
    new_group();
    spawn(Some(evt002_all_waiter), c"wait", 2);
    spawn(Some(evt002_all_setter), c"set", 1);
    vTaskStartScheduler();
    assert_eq!(get(2), 0, "waiter returned before any bit was set");
    assert_eq!(get(3), 0, "waiter returned with one of two bits set");
    assert_eq!(get(4), 1, "waiter did not return when both bits were set");
    assert_eq!(get(0) & 0x3, 0x3);
}

extern "C" fn evt002_any_waiter(_arg: *mut c_void) {
    let got = xEventGroupWaitBits(group(), 0x3, pdFALSE, pdFALSE, portMAX_DELAY);
    put(0, got);
    put(1, 1);
}

extern "C" fn evt002_any_setter(_arg: *mut c_void) {
    put(2, get(1));
    xEventGroupSetBits(group(), 0x8);
    put(3, get(1));
    xEventGroupSetBits(group(), 0x2);
    put(4, get(1));
    vTaskEndScheduler();
}

/// STD-EVT-002: Wait for event bits
/// @relation(SRS-EVT-002)
#[test]
fn std_evt_002_any_bit_wait_returns_when_one_bit_is_set() {
    let _guard = test_lock();
    clear_records();
    new_group();
    spawn(Some(evt002_any_waiter), c"wait", 2);
    spawn(Some(evt002_any_setter), c"set", 1);
    vTaskStartScheduler();
    assert_eq!(get(2), 0, "waiter returned before any bit was set");
    assert_eq!(get(3), 0, "waiter returned for a bit it did not request");
    assert_eq!(get(4), 1, "waiter did not return when one requested bit was set");
    assert_eq!(get(0) & 0x3, 0x2);
}

extern "C" fn evt002_clear_waiter(_arg: *mut c_void) {
    let got = xEventGroupWaitBits(group(), 0x4, pdTRUE, pdFALSE, portMAX_DELAY);
    put(0, got);
    put(1, xEventGroupWaitBits(group(), 0x4, pdFALSE, pdFALSE, 0));
    xEventGroupSetBits(group(), 0x4);
    put(2, xEventGroupWaitBits(group(), 0x4, pdTRUE, pdFALSE, portMAX_DELAY));
    put(3, xEventGroupWaitBits(group(), 0x4, pdFALSE, pdFALSE, 0));
    xEventGroupSetBits(group(), 0x4);
    put(4, xEventGroupWaitBits(group(), 0x4, pdFALSE, pdFALSE, portMAX_DELAY));
    put(5, xEventGroupWaitBits(group(), 0x4, pdFALSE, pdFALSE, 0));
    vTaskEndScheduler();
}

extern "C" fn evt002_clear_setter(_arg: *mut c_void) {
    xEventGroupSetBits(group(), 0x14);
}

/// STD-EVT-002: Wait for event bits
/// @relation(SRS-EVT-002)
#[test]
fn std_evt_002_clear_on_exit_bits_read_back_clear() {
    let _guard = test_lock();
    clear_records();
    new_group();
    spawn(Some(evt002_clear_waiter), c"wait", 2);
    spawn(Some(evt002_clear_setter), c"set", 1);
    vTaskStartScheduler();
    assert_eq!(
        get(0),
        0x14,
        "blocked wait did not return the bits that met the condition"
    );
    assert_eq!(
        get(1),
        0x10,
        "clear-on-exit left the waited bit set, or cleared another bit"
    );
    assert_eq!(
        get(2),
        0x14,
        "wait on a bit that was already set did not return the bits"
    );
    assert_eq!(get(3), 0x10, "clear-on-exit without blocking left the waited bit set");
    assert_eq!(get(4), 0x14);
    assert_eq!(get(5), 0x14, "a wait without clear-on-exit cleared the bit");
}

extern "C" fn evt002_timeout_waiter(_arg: *mut c_void) {
    xEventGroupSetBits(group(), 0x10);
    vTaskDelay(1);
    let start = xTaskGetTickCount();
    put(0, xEventGroupWaitBits(group(), 0x1, pdTRUE, pdFALSE, 5));
    put(1, xTaskGetTickCount().wrapping_sub(start));
    let start = xTaskGetTickCount();
    put(2, xEventGroupWaitBits(group(), 0x3, pdFALSE, pdTRUE, 5));
    put(3, xTaskGetTickCount().wrapping_sub(start));
    let start = xTaskGetTickCount();
    put(4, xEventGroupWaitBits(group(), 0x1, pdFALSE, pdFALSE, 0));
    put(5, xTaskGetTickCount().wrapping_sub(start));
    put(6, 1);
    vTaskEndScheduler();
}

/// STD-EVT-002: Wait for event bits
/// @relation(SRS-EVT-002)
#[test]
fn std_evt_002_timeout_of_five_ticks_returns_the_bits_then_set() {
    let _guard = test_lock();
    clear_records();
    new_group();
    spawn(Some(evt002_timeout_waiter), c"wait", 2);
    vTaskStartScheduler();
    assert_eq!(get(6), 1);
    assert_eq!(get(0), 0x10, "timeout did not return the bits then set");
    assert_eq!(get(1), 5, "any-bit wait did not block for 5 ticks");
    assert_eq!(get(2), 0x10);
    assert_eq!(get(3), 5, "all-bits wait did not block for 5 ticks");
    assert_eq!(get(4), 0x10, "zero-tick wait did not return the bits then set");
    assert_eq!(get(5), 0, "zero-tick wait blocked");
}
