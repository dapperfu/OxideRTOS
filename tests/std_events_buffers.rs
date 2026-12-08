//! Host development checks for event groups, stream buffers, and message buffers.
//!
//! These checks are written from the Software Test Description cases STD-EVT-* and STD-BUF-*.
//! They run on the hosted x86-64 build. They do not replace the bench procedure and they are
//! not qualification evidence. Where a case uses a pin and an analyzer capture, the checks
//! record order and tick counts in atomics instead.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    configUSE_16_BIT_TICKS, pdFALSE, pdPASS, pdTRUE, portMAX_DELAY, pvPortMalloc, set_asserts, test_lock,
    vPortSimulateInterruptEnter, vPortSimulateInterruptExit, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler,
    xEventGroupClearBits, xEventGroupCreate, xEventGroupCreateStatic, xEventGroupSetBits, xEventGroupSetBitsFromISR,
    xEventGroupSync, xEventGroupWaitBits, xMessageBufferCreate, xMessageBufferReceive, xMessageBufferSend,
    xPortGetFreeHeapSize, xStreamBufferCreate, xStreamBufferCreateStatic, xStreamBufferReceive,
    xStreamBufferReceiveFromISR, xStreamBufferSend, xStreamBufferSendFromISR, xTaskCreate, xTaskGetTickCount,
    BaseType_t, EventGroupHandle_t, MessageBufferHandle_t, StaticEventGroup_t, StaticStreamBuffer_t,
    StreamBufferHandle_t, TaskFunction_t, TaskHandle_t, ASSERT_HITS, MALLOC_FAIL_HITS,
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

extern "C" fn evt003_waiter(_arg: *mut c_void) {
    put(0, xEventGroupWaitBits(group(), 0x3, pdFALSE, pdTRUE, portMAX_DELAY));
    put(1, 1);
    put(2, xEventGroupWaitBits(group(), 0xC, pdFALSE, pdTRUE, portMAX_DELAY));
    put(1, 2);
}

extern "C" fn evt003_setter(_arg: *mut c_void) {
    // Step 1: the task set wakes the waiter.
    put(3, get(1));
    put(4, xEventGroupSetBits(group(), 0x3));
    put(5, get(1));
    // Step 2: the clear removes those bits and the read-back shows it.
    put(6, xEventGroupClearBits(group(), 0x3));
    put(7, xEventGroupClearBits(group(), 0));
    // Step 3: the set from an interrupt does not block and the waiter runs after the interrupt.
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    let code = xEventGroupSetBitsFromISR(group(), 0xC, &mut woken);
    put(8, get(1));
    vPortSimulateInterruptExit();
    put(9, get(1));
    put(10, code as u32);
    put(11, woken as u32);
    vTaskEndScheduler();
}

/// STD-EVT-003: Set and clear event bits
/// @relation(SRS-EVT-003)
#[test]
fn std_evt_003_set_wakes_the_waiter_and_clear_removes_the_bits() {
    let _guard = test_lock();
    clear_records();
    new_group();
    spawn(Some(evt003_waiter), c"wait", 2);
    spawn(Some(evt003_setter), c"set", 1);
    vTaskStartScheduler();
    assert_eq!(get(3), 0, "waiter ran before the set");
    assert_eq!(get(5), 1, "the task set did not wake the waiter");
    assert_eq!(get(0), 0x3);
    assert_eq!(get(4), 0x3, "set did not return the group value");
    assert_eq!(get(6), 0x3, "clear did not return the value from before the clear");
    assert_eq!(get(7), 0, "the cleared bits read back set");
    assert_eq!(get(8), 1, "waiter ran inside the interrupt");
    assert_eq!(get(9), 2, "waiter did not run after the interrupt returned");
    assert_eq!(get(2), 0xC);
    assert_eq!(get(10), pdPASS as u32);
    assert_eq!(get(11), pdTRUE as u32, "higher-priority-task-woken flag was not set");
}

static ORDER: AtomicU32 = AtomicU32::new(0);

fn next_order() -> u32 {
    ORDER.fetch_add(1, Ordering::SeqCst) + 1
}

extern "C" fn evt003_low_clear_waiter(_arg: *mut c_void) {
    put(0, xEventGroupWaitBits(group(), 0x1, pdTRUE, pdFALSE, portMAX_DELAY));
    put(1, next_order());
}

extern "C" fn evt003_high_clear_waiter(_arg: *mut c_void) {
    put(2, xEventGroupWaitBits(group(), 0x1, pdTRUE, pdFALSE, portMAX_DELAY));
    put(3, next_order());
}

extern "C" fn evt003_unmet_waiter(_arg: *mut c_void) {
    put(4, xEventGroupWaitBits(group(), 0x6, pdFALSE, pdTRUE, 3));
    put(5, next_order());
    put(9, xEventGroupSetBits(group(), 0x8));
    vTaskEndScheduler();
}

extern "C" fn evt003_multi_setter(_arg: *mut c_void) {
    put(6, xEventGroupSetBits(group(), 0x3));
    put(7, next_order());
    put(8, xEventGroupClearBits(group(), 0));
}

/// STD-EVT-003: Set and clear event bits
/// @relation(SRS-EVT-003)
#[test]
fn std_evt_003_set_wakes_every_waiter_whose_condition_is_met() {
    let _guard = test_lock();
    clear_records();
    ORDER.store(0, Ordering::SeqCst);
    new_group();
    spawn(Some(evt003_low_clear_waiter), c"low", 3);
    spawn(Some(evt003_high_clear_waiter), c"high", 4);
    spawn(Some(evt003_unmet_waiter), c"unmet", 2);
    spawn(Some(evt003_multi_setter), c"set", 1);
    vTaskStartScheduler();
    assert_eq!(get(2), 0x3, "higher waiter did not see the set bits");
    assert_eq!(
        get(0),
        0x3,
        "second waiter on the same bit was not woken with the set bits"
    );
    assert_eq!(get(3), 1, "higher-priority waiter did not run first");
    assert_eq!(get(1), 2, "lower-priority waiter did not run second");
    assert_eq!(get(7), 3, "setter ran before the woken waiters");
    assert_eq!(get(6), 0x2, "set did not return the value after the clear-on-exit");
    assert_eq!(get(8), 0x2);
    assert_eq!(get(5), 4, "a waiter whose condition was not met was woken by the set");
    assert_eq!(get(4), 0x2, "the unmet waiter did not time out with the bits then set");
    assert_eq!(get(9), 0xA, "set with no waiter did not return the group value");
}

extern "C" fn evt004_first(_arg: *mut c_void) {
    put(0, xEventGroupSync(group(), 0x1, 0x3, portMAX_DELAY));
    put(1, 1);
}

extern "C" fn evt004_second(_arg: *mut c_void) {
    // Step 1: the first caller is still inside its sync.
    put(2, get(1));
    put(3, xEventGroupClearBits(group(), 0));
    // Step 2: the second call completes the rendezvous for both callers.
    put(4, xEventGroupSync(group(), 0x2, 0x3, portMAX_DELAY));
    put(5, get(1));
    put(6, xEventGroupClearBits(group(), 0));
    // Step 3: a call made when the bits are already set does not wait.
    xEventGroupSetBits(group(), 0x3);
    let start = xTaskGetTickCount();
    put(7, xEventGroupSync(group(), 0, 0x3, 5));
    put(8, xTaskGetTickCount().wrapping_sub(start));
    put(9, xEventGroupClearBits(group(), 0));
    // A call that never meets its rendezvous waits for the supplied tick count.
    let start = xTaskGetTickCount();
    put(10, xEventGroupSync(group(), 0x1, 0x3, 4));
    put(11, xTaskGetTickCount().wrapping_sub(start));
    vTaskEndScheduler();
}

/// STD-EVT-004: Event rendezvous
/// @relation(SRS-EVT-004)
#[test]
fn std_evt_004_sync_waits_for_both_callers() {
    let _guard = test_lock();
    clear_records();
    new_group();
    spawn(Some(evt004_first), c"first", 2);
    spawn(Some(evt004_second), c"second", 1);
    vTaskStartScheduler();
    assert_eq!(
        get(2),
        0,
        "first caller finished its sync before the second caller called"
    );
    assert_eq!(get(3), 0x1, "first caller's bit was not set while it waited");
    assert_eq!(get(5), 1, "first caller did not finish when the second caller called");
    assert_eq!(get(0) & 0x3, 0x3, "first caller did not return every rendezvous bit");
    assert_eq!(get(4) & 0x3, 0x3, "second caller did not return every rendezvous bit");
    assert_eq!(get(6), 0, "rendezvous bits were not cleared after the rendezvous");
    assert_eq!(get(7) & 0x3, 0x3, "already-set call did not return the rendezvous bits");
    assert_eq!(get(8), 0, "already-set call waited");
    assert_eq!(get(9), 0);
    assert_eq!(get(10), 0x1, "timed-out sync did not return the bits then set");
    assert_eq!(get(11), 4, "unmet sync did not wait for the supplied tick count");
}

fn assert_hits() -> u32 {
    ASSERT_HITS.load(Ordering::SeqCst)
}

/// STD-EVT-005: Event bit width
/// @relation(SRS-EVT-005)
#[test]
fn std_evt_005_bit_23_is_an_application_bit_and_bit_24_is_not() {
    let _guard = test_lock();
    assert_eq!(
        configUSE_16_BIT_TICKS, 0,
        "this check is written for the 32-bit tick image"
    );
    new_group();
    let bit23 = 1u32 << 23;
    let bit24 = 1u32 << 24;

    // Set and wait on bit 23.
    let before = assert_hits();
    assert_eq!(xEventGroupSetBits(group(), bit23), bit23);
    assert_eq!(xEventGroupWaitBits(group(), bit23, pdFALSE, pdTRUE, 0), bit23);
    assert_eq!(assert_hits(), before, "bit 23 ran the assertion hook");

    // Attempt bit 24 and record the rejection and the assertion hook.
    assert_eq!(
        xEventGroupSetBits(group(), bit24),
        bit23,
        "bit 24 was stored as an application bit"
    );
    assert_eq!(
        assert_hits(),
        before + 1,
        "a set of bit 24 did not run the assertion hook"
    );
    assert_eq!(xEventGroupWaitBits(group(), bit24, pdFALSE, pdFALSE, 0), bit23);
    assert_eq!(
        assert_hits(),
        before + 2,
        "a wait on bit 24 did not run the assertion hook"
    );
    assert_eq!(xEventGroupSync(group(), bit24, bit23, 0) & bit24, 0);
    assert_eq!(
        assert_hits(),
        before + 3,
        "a sync that sets bit 24 did not run the assertion hook"
    );
    assert_eq!(xEventGroupSetBits(group(), bit23), bit23);
    assert_eq!(xEventGroupClearBits(group(), bit24), bit23);
    assert_eq!(
        assert_hits(),
        before + 4,
        "a clear of bit 24 did not run the assertion hook"
    );
    assert_eq!(
        xEventGroupClearBits(group(), 0),
        bit23,
        "a clear of bit 24 changed an application bit"
    );

    // Every bit above bit 23 is rejected, and every bit up to bit 23 is accepted.
    assert_eq!(xEventGroupClearBits(group(), 0x00FF_FFFF), bit23);
    let before = assert_hits();
    assert_eq!(xEventGroupSetBits(group(), 0xFF00_0000), 0);
    assert_eq!(assert_hits(), before + 1);
    assert_eq!(xEventGroupSetBits(group(), 0x00FF_FFFF), 0x00FF_FFFF);
    assert_eq!(assert_hits(), before + 1);

    // With assertions off, bit 24 is still not an application bit.
    set_asserts(false);
    let before = assert_hits();
    assert_eq!(xEventGroupSetBits(group(), bit24) & bit24, 0);
    assert_eq!(assert_hits(), before);
    set_asserts(true);
}

/// STD-EVT-005: Event bit width
/// @relation(SRS-EVT-005)
///
/// The host cannot build the alternate image where configUSE_16_BIT_TICKS is 1. This check
/// covers only the mask that the kernel selects from that setting.
#[test]
fn std_evt_005_application_bit_mask_follows_the_tick_width_setting() {
    let wide = oxide_rtos::config::event_application_bits(false);
    assert_eq!(wide.count_ones(), 24);
    assert_ne!(wide & (1 << 23), 0);
    assert_eq!(wide & (1 << 24), 0);
    assert_eq!(wide >> 24, 0);

    let narrow = oxide_rtos::config::event_application_bits(true);
    assert_eq!(narrow.count_ones(), 8);
    assert_ne!(narrow & (1 << 7), 0);
    assert_eq!(narrow & (1 << 8), 0);
    assert_eq!(narrow >> 8, 0);
}

fn send_bytes(stream: StreamBufferHandle_t, data: &[u8], wait: u32) -> usize {
    xStreamBufferSend(stream, data.as_ptr().cast(), data.len(), wait)
}

fn receive_bytes(stream: StreamBufferHandle_t, out: &mut [u8], wait: u32) -> usize {
    xStreamBufferReceive(stream, out.as_mut_ptr().cast(), out.len(), wait)
}

/// STD-BUF-001: Stream buffer creation
/// @relation(SRS-BUF-001)
#[test]
fn std_buf_001_stream_buffer_creation() {
    let _guard = test_lock();
    let dynamic = xStreamBufferCreate(16, 4);
    assert!(!dynamic.is_null());

    let mut object = StaticStreamBuffer_t { bytes: [0; 256] };
    let mut storage = [0u8; 16];
    let hooks_before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    let heap_before = xPortGetFreeHeapSize();
    let fixed = xStreamBufferCreateStatic(16, 4, storage.as_mut_ptr(), &mut object);
    assert!(!fixed.is_null());
    assert_ne!(dynamic, fixed);
    assert_eq!(fixed, &mut object as *mut StaticStreamBuffer_t as *mut c_void);

    let mut out = [0u8; 4];
    assert_eq!(send_bytes(dynamic, &[0x5A], 0), 1);
    assert_eq!(receive_bytes(dynamic, &mut out, 0), 1);
    assert_eq!(out[0], 0x5A);

    let mut out = [0u8; 4];
    assert_eq!(send_bytes(fixed, &[0xA5], 0), 1);
    let stored = unsafe { core::ptr::read_volatile(&raw const storage) };
    assert!(
        stored.contains(&0xA5),
        "the static buffer did not store the byte in the caller storage"
    );
    assert_eq!(receive_bytes(fixed, &mut out, 0), 1);
    assert_eq!(out[0], 0xA5);

    assert_eq!(xPortGetFreeHeapSize(), heap_before, "the static call used the heap");
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hooks_before);
}

/// STD-BUF-001: Stream buffer creation
/// @relation(SRS-BUF-001)
#[test]
fn std_buf_001_dynamic_buffer_holds_the_given_byte_capacity() {
    let _guard = test_lock();
    let stream = xStreamBufferCreate(16, 1);
    assert!(!stream.is_null());
    let data = [7u8; 16];
    assert_eq!(send_bytes(stream, &data, 0), 16);
    assert_eq!(
        send_bytes(stream, &[8], 0),
        0,
        "the buffer took more than its byte capacity"
    );
    let mut out = [0u8; 32];
    assert_eq!(receive_bytes(stream, &mut out, 0), 16);
    assert_eq!(out[..16], data);
}

/// STD-BUF-001: Stream buffer creation
/// @relation(SRS-BUF-001)
#[test]
fn std_buf_001_failed_dynamic_creation_returns_null() {
    let _guard = test_lock();
    exhaust_heap();
    let hooks_before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    assert!(xStreamBufferCreate(16, 1).is_null());
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hooks_before + 1);

    let mut object = StaticStreamBuffer_t { bytes: [0; 256] };
    let mut storage = [0u8; 16];
    let fixed = xStreamBufferCreateStatic(16, 1, storage.as_mut_ptr(), &mut object);
    assert!(!fixed.is_null());
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hooks_before + 1);
}

static STREAM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

fn stream() -> StreamBufferHandle_t {
    STREAM.load(Ordering::SeqCst)
}

fn new_stream(capacity: usize, trigger: usize) {
    let handle = xStreamBufferCreate(capacity, trigger);
    assert!(!handle.is_null());
    STREAM.store(handle, Ordering::SeqCst);
}

fn receive_one(wait: u32) -> u32 {
    let mut out = [0xEEu8; 1];
    if receive_bytes(stream(), &mut out, wait) == 1 {
        u32::from(out[0])
    } else {
        0xFFFF
    }
}

fn pack(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0u32, |acc, byte| (acc << 8) | u32::from(*byte))
}

extern "C" fn buf002_order(_arg: *mut c_void) {
    // Step 1: send the three bytes and receive them.
    put(0, send_bytes(stream(), &[1, 2, 3], 0) as u32);
    put(1, receive_one(0));
    put(2, receive_one(0));
    put(3, receive_one(0));
    // The order also holds when the stored bytes wrap past the end of the storage.
    let mut wrapped = 1;
    for round in 0u8..6 {
        let data = [round, round.wrapping_add(50), round.wrapping_add(100)];
        let mut out = [0u8; 3];
        if send_bytes(stream(), &data, 0) != 3 || receive_bytes(stream(), &mut out, 0) != 3 || out != data {
            wrapped = 0;
        }
    }
    put(4, wrapped);
    // Step 2: receive on the empty buffer.
    vTaskDelay(1);
    let mut out = [0u8; 4];
    let start = xTaskGetTickCount();
    put(5, receive_bytes(stream(), &mut out, 4) as u32);
    put(6, xTaskGetTickCount().wrapping_sub(start));
    let start = xTaskGetTickCount();
    put(7, receive_bytes(stream(), &mut out, 0) as u32);
    put(8, xTaskGetTickCount().wrapping_sub(start));
    put(9, 1);
    vTaskEndScheduler();
}

/// STD-BUF-002: Stream byte order
/// @relation(SRS-BUF-002)
#[test]
fn std_buf_002_bytes_come_out_in_order_and_empty_receive_times_out() {
    let _guard = test_lock();
    clear_records();
    new_stream(8, 1);
    spawn(Some(buf002_order), c"order", 2);
    vTaskStartScheduler();
    assert_eq!(get(9), 1);
    assert_eq!(get(0), 3);
    assert_eq!(
        [get(1), get(2), get(3)],
        [1, 2, 3],
        "bytes were not received in the order sent"
    );
    assert_eq!(get(4), 1, "byte order was lost when the storage wrapped");
    assert_eq!(get(5), 0, "the empty receive returned bytes");
    assert_eq!(get(6), 4, "the empty receive did not block for 4 ticks");
    assert_eq!(get(7), 0);
    assert_eq!(get(8), 0, "a zero-tick receive blocked");
}

extern "C" fn buf002_send_timeout(_arg: *mut c_void) {
    put(0, send_bytes(stream(), &[1, 2], 0) as u32);
    vTaskDelay(1);
    // Room for two of four bytes: the send waits, then moves the part that fits.
    let start = xTaskGetTickCount();
    put(1, send_bytes(stream(), &[3, 4, 5, 6], 3) as u32);
    put(2, xTaskGetTickCount().wrapping_sub(start));
    // Full buffer.
    let start = xTaskGetTickCount();
    put(3, send_bytes(stream(), &[9], 0) as u32);
    put(4, xTaskGetTickCount().wrapping_sub(start));
    let start = xTaskGetTickCount();
    put(5, send_bytes(stream(), &[9], 2) as u32);
    put(6, xTaskGetTickCount().wrapping_sub(start));
    let mut out = [0u8; 8];
    put(7, receive_bytes(stream(), &mut out, 0) as u32);
    put(8, pack(&out[..4]));
    // A zero-tick send of more than fits moves the part that fits at once.
    let start = xTaskGetTickCount();
    put(9, send_bytes(stream(), &[1, 2, 3, 4, 5, 6], 0) as u32);
    put(10, xTaskGetTickCount().wrapping_sub(start));
    put(11, 1);
    vTaskEndScheduler();
}

/// STD-BUF-002: Stream byte order
/// @relation(SRS-BUF-002)
#[test]
fn std_buf_002_send_blocks_up_to_the_tick_count_then_moves_what_fits() {
    let _guard = test_lock();
    clear_records();
    new_stream(4, 1);
    spawn(Some(buf002_send_timeout), c"send", 2);
    vTaskStartScheduler();
    assert_eq!(get(11), 1);
    assert_eq!(get(0), 2);
    assert_eq!(get(1), 2, "a timed-out send did not return the count that fit");
    assert_eq!(
        get(2),
        3,
        "the send did not wait 3 ticks for room for the whole request"
    );
    assert_eq!(get(3), 0);
    assert_eq!(get(4), 0, "a zero-tick send to a full buffer blocked");
    assert_eq!(get(5), 0);
    assert_eq!(get(6), 2, "a send to a full buffer did not block for 2 ticks");
    assert_eq!(get(7), 4);
    assert_eq!(get(8), 0x0102_0304, "a partial send broke the byte order");
    assert_eq!(get(9), 4);
    assert_eq!(get(10), 0);
}

extern "C" fn buf002_writer(_arg: *mut c_void) {
    put(0, send_bytes(stream(), &[1, 2, 3, 4], 0) as u32);
    // The reader frees one byte after 2 ticks. That is not enough room, so the wait goes on
    // to the supplied tick count, measured from the call.
    let start = xTaskGetTickCount();
    put(1, send_bytes(stream(), &[5, 6, 7], 6) as u32);
    put(2, xTaskGetTickCount().wrapping_sub(start));
    // The reader frees two bytes, one tick apart. The send completes on the second.
    let start = xTaskGetTickCount();
    put(3, send_bytes(stream(), &[8, 9], 10) as u32);
    put(4, xTaskGetTickCount().wrapping_sub(start));
    put(5, 1);
    vTaskEndScheduler();
}

extern "C" fn buf002_reader(_arg: *mut c_void) {
    vTaskDelay(2);
    put(6, receive_one(0));
    vTaskDelay(5);
    put(7, receive_one(0));
    vTaskDelay(1);
    // The writer runs as soon as this receive makes room.
    let _ = receive_one(0);
}

/// STD-BUF-002: Stream byte order
/// @relation(SRS-BUF-002)
#[test]
fn std_buf_002_send_wait_is_limited_to_the_supplied_tick_count() {
    let _guard = test_lock();
    clear_records();
    new_stream(4, 1);
    spawn(Some(buf002_writer), c"writer", 2);
    spawn(Some(buf002_reader), c"reader", 1);
    vTaskStartScheduler();
    assert_eq!(get(5), 1);
    assert_eq!(get(0), 4);
    assert_eq!(get(6), 1);
    assert_eq!(get(1), 1, "the timed-out send did not move the one byte that fit");
    assert_eq!(get(2), 6, "the send wait was not 6 ticks from the call");
    assert_eq!(get(7), 2);
    assert_eq!(
        get(3),
        2,
        "the send did not complete when room for the whole request appeared"
    );
    assert_eq!(get(4), 2, "the send did not complete on the tick that made room");
}

extern "C" fn buf003_reader(_arg: *mut c_void) {
    let mut out = [0u8; 8];
    put(0, receive_bytes(stream(), &mut out, portMAX_DELAY) as u32);
    put(1, pack(&out[..4]));
    put(2, 1);
    // Second round, for the send from an interrupt.
    let mut out = [0u8; 8];
    put(3, receive_bytes(stream(), &mut out, portMAX_DELAY) as u32);
    put(2, 2);
}

extern "C" fn buf003_writer(_arg: *mut c_void) {
    // Step 2: three bytes leave the reader blocked.
    let mut early = 0;
    for byte in [1u8, 2, 3] {
        send_bytes(stream(), &[byte], 0);
        early += get(2);
    }
    put(4, early);
    // Step 3: the fourth byte wakes the reader.
    send_bytes(stream(), &[4], 0);
    put(5, get(2));
    // The same level applies to bytes stored from an interrupt.
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    let data = [5u8, 6, 7];
    xStreamBufferSendFromISR(stream(), data.as_ptr().cast(), 3, &mut woken);
    put(6, woken as u32);
    vPortSimulateInterruptExit();
    put(7, get(2));
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    let data = [8u8];
    xStreamBufferSendFromISR(stream(), data.as_ptr().cast(), 1, &mut woken);
    put(8, woken as u32);
    vPortSimulateInterruptExit();
    put(9, get(2));
    vTaskEndScheduler();
}

/// STD-BUF-003: Stream trigger level
/// @relation(SRS-BUF-003)
#[test]
fn std_buf_003_reader_wakes_on_the_fourth_byte_and_not_before() {
    let _guard = test_lock();
    clear_records();
    new_stream(16, 4);
    spawn(Some(buf003_reader), c"reader", 2);
    spawn(Some(buf003_writer), c"writer", 1);
    vTaskStartScheduler();
    assert_eq!(get(4), 0, "the reader woke before the fourth byte");
    assert_eq!(get(5), 1, "the reader did not wake when the fourth byte was stored");
    assert_eq!(get(0), 4);
    assert_eq!(get(1), 0x0102_0304);
    assert_eq!(
        get(6),
        pdFALSE as u32,
        "three bytes from an interrupt reported a woken task"
    );
    assert_eq!(get(7), 1, "the reader woke on three bytes stored from an interrupt");
    assert_eq!(
        get(8),
        pdTRUE as u32,
        "the fourth byte from an interrupt did not report the woken reader"
    );
    assert_eq!(
        get(9),
        2,
        "the reader did not run after the interrupt that stored the fourth byte"
    );
    assert_eq!(get(3), 4);
}

extern "C" fn buf003_timed_reader(_arg: *mut c_void) {
    let mut out = [0u8; 8];
    let start = xTaskGetTickCount();
    put(0, receive_bytes(stream(), &mut out, 5) as u32);
    put(1, xTaskGetTickCount().wrapping_sub(start));
    put(2, pack(&out[..3]));
    vTaskEndScheduler();
}

extern "C" fn buf003_short_writer(_arg: *mut c_void) {
    send_bytes(stream(), &[1, 2, 3], 0);
}

/// STD-BUF-003: Stream trigger level
/// @relation(SRS-BUF-003)
#[test]
fn std_buf_003_reader_below_the_trigger_level_stays_blocked_until_its_timeout() {
    let _guard = test_lock();
    clear_records();
    new_stream(16, 4);
    spawn(Some(buf003_timed_reader), c"reader", 2);
    spawn(Some(buf003_short_writer), c"writer", 1);
    vTaskStartScheduler();
    assert_eq!(get(1), 5, "three bytes woke a reader whose trigger level is 4");
    assert_eq!(get(0), 3);
    assert_eq!(get(2), 0x01_0203);
}

extern "C" fn buf003_burst_writer(_arg: *mut c_void) {
    put(4, get(2));
    send_bytes(stream(), &[1, 2, 3, 4, 5], 0);
    put(5, get(2));
    vTaskEndScheduler();
}

/// STD-BUF-003: Stream trigger level
/// @relation(SRS-BUF-003)
#[test]
fn std_buf_003_one_send_that_reaches_the_trigger_level_wakes_the_reader() {
    let _guard = test_lock();
    clear_records();
    new_stream(16, 4);
    spawn(Some(buf003_reader), c"reader", 2);
    spawn(Some(buf003_burst_writer), c"writer", 1);
    vTaskStartScheduler();
    assert_eq!(get(4), 0);
    assert_eq!(get(5), 1);
    assert_eq!(get(0), 5);
    assert_eq!(get(1), 0x0102_0304);
}

fn send_message(buffer: MessageBufferHandle_t, data: &[u8], wait: u32) -> usize {
    xMessageBufferSend(buffer, data.as_ptr().cast(), data.len(), wait)
}

fn receive_message(buffer: MessageBufferHandle_t, out: &mut [u8], wait: u32) -> usize {
    xMessageBufferReceive(buffer, out.as_mut_ptr().cast(), out.len(), wait)
}

/// STD-BUF-004: Message buffer messages
/// @relation(SRS-BUF-004)
#[test]
fn std_buf_004_each_receive_returns_one_message_with_its_own_length() {
    let _guard = test_lock();
    let buffer = xMessageBufferCreate(32);
    assert!(!buffer.is_null());

    // Step 1: send both messages.
    assert_eq!(send_message(buffer, &[0xA1, 0xA2], 0), 2);
    assert_eq!(send_message(buffer, &[0xB1, 0xB2, 0xB3, 0xB4, 0xB5], 0), 5);

    // Step 2: receive twice.
    let mut first = [0u8; 16];
    assert_eq!(
        receive_message(buffer, &mut first, 0),
        2,
        "first receive did not return the 2-byte message"
    );
    assert_eq!(first[..2], [0xA1, 0xA2]);
    assert_eq!(
        first[2..],
        [0u8; 14],
        "bytes of the second message were merged into the first"
    );
    let mut second = [0u8; 16];
    assert_eq!(
        receive_message(buffer, &mut second, 0),
        5,
        "second receive did not return the 5-byte message"
    );
    assert_eq!(second[..5], [0xB1, 0xB2, 0xB3, 0xB4, 0xB5]);
    assert_eq!(second[5..], [0u8; 11]);
    let mut third = [0u8; 16];
    assert_eq!(
        receive_message(buffer, &mut third, 0),
        0,
        "a receive on the empty buffer returned a message"
    );
}

/// STD-BUF-004: Message buffer messages
/// @relation(SRS-BUF-004)
#[test]
fn std_buf_004_a_message_is_moved_whole_or_not_at_all() {
    let _guard = test_lock();
    let buffer = xMessageBufferCreate(16);
    assert!(!buffer.is_null());

    // A receive area smaller than the next message leaves that message in the buffer.
    assert_eq!(send_message(buffer, &[1, 2, 3, 4, 5], 0), 5);
    let mut small = [0u8; 4];
    assert_eq!(receive_message(buffer, &mut small, 0), 0);
    assert_eq!(
        small, [0u8; 4],
        "part of a message was copied into a receive area that is too small"
    );

    // A message that does not fit in the free space is not stored in part.
    assert_eq!(send_message(buffer, &[6, 7, 8, 9, 10, 11, 12, 13], 0), 0);
    let mut out = [0u8; 16];
    assert_eq!(receive_message(buffer, &mut out, 0), 5);
    assert_eq!(out[..5], [1, 2, 3, 4, 5]);
    assert_eq!(
        receive_message(buffer, &mut out, 0),
        0,
        "part of a message that did not fit was stored"
    );
}

extern "C" fn buf004_timeouts(_arg: *mut c_void) {
    let buffer: MessageBufferHandle_t = stream();
    let mut out = [0u8; 16];
    vTaskDelay(1);
    // Receive on an empty message buffer.
    let start = xTaskGetTickCount();
    put(0, receive_message(buffer, &mut out, 3) as u32);
    put(1, xTaskGetTickCount().wrapping_sub(start));
    // Send when there is no room for the whole message.
    put(2, send_message(buffer, &[1, 2, 3, 4, 5, 6], 0) as u32);
    let start = xTaskGetTickCount();
    put(3, send_message(buffer, &[7, 8, 9, 10, 11, 12], 3) as u32);
    put(4, xTaskGetTickCount().wrapping_sub(start));
    // A message larger than the whole buffer can never be sent, so the call does not wait.
    let start = xTaskGetTickCount();
    put(5, send_message(buffer, &[0u8; 32], 3) as u32);
    put(6, xTaskGetTickCount().wrapping_sub(start));
    put(7, receive_message(buffer, &mut out, 0) as u32);
    put(8, pack(&out[..4]));
    put(9, receive_message(buffer, &mut out, 0) as u32);
    put(10, 1);
    vTaskEndScheduler();
}

/// STD-BUF-004: Message buffer messages
/// @relation(SRS-BUF-004)
#[test]
fn std_buf_004_message_send_and_receive_block_and_time_out() {
    let _guard = test_lock();
    clear_records();
    let buffer = xMessageBufferCreate(16);
    assert!(!buffer.is_null());
    STREAM.store(buffer, Ordering::SeqCst);
    spawn(Some(buf004_timeouts), c"msg", 2);
    vTaskStartScheduler();
    assert_eq!(get(10), 1);
    assert_eq!(get(0), 0);
    assert_eq!(
        get(1),
        3,
        "a receive on an empty message buffer did not block for 3 ticks"
    );
    assert_eq!(get(2), 6);
    assert_eq!(get(3), 0, "a message was stored without room for all of it");
    assert_eq!(get(4), 3, "a send without room did not block for 3 ticks");
    assert_eq!(get(5), 0);
    assert_eq!(get(6), 0, "a send that can never fit waited");
    assert_eq!(get(7), 6);
    assert_eq!(get(8), 0x0102_0304);
    assert_eq!(get(9), 0);
}

extern "C" fn buf004_reader(_arg: *mut c_void) {
    let buffer: MessageBufferHandle_t = stream();
    let mut out = [0u8; 16];
    put(0, receive_message(buffer, &mut out, portMAX_DELAY) as u32);
    put(1, pack(&out[..3]));
    put(2, 1);
}

extern "C" fn buf004_writer(_arg: *mut c_void) {
    let buffer: MessageBufferHandle_t = stream();
    put(3, get(2));
    put(4, send_message(buffer, &[9, 8, 7], 0) as u32);
    put(5, get(2));
    vTaskEndScheduler();
}

/// STD-BUF-004: Message buffer messages
/// @relation(SRS-BUF-004)
#[test]
fn std_buf_004_blocked_receive_returns_the_message_when_it_is_sent() {
    let _guard = test_lock();
    clear_records();
    let buffer = xMessageBufferCreate(16);
    assert!(!buffer.is_null());
    STREAM.store(buffer, Ordering::SeqCst);
    spawn(Some(buf004_reader), c"reader", 2);
    spawn(Some(buf004_writer), c"writer", 1);
    vTaskStartScheduler();
    assert_eq!(get(3), 0);
    assert_eq!(get(4), 3);
    assert_eq!(
        get(5),
        1,
        "the blocked receive did not return when the message was sent"
    );
    assert_eq!(get(0), 3);
    assert_eq!(get(1), 0x09_0807);
}

extern "C" fn buf005_reader(_arg: *mut c_void) {
    put(0, receive_one(portMAX_DELAY));
    put(1, receive_one(portMAX_DELAY));
    put(2, receive_one(portMAX_DELAY));
}

extern "C" fn buf005_writer(_arg: *mut c_void) {
    // Step 1: one writer and one reader transfer one byte.
    let before = assert_hits();
    put(3, send_bytes(stream(), &[0x11], 0) as u32);
    put(4, assert_hits().wrapping_sub(before));
    vTaskDelay(3);
    // The first pair still works after the second writer and the second reader were refused.
    let before = assert_hits();
    put(5, send_bytes(stream(), &[0x22], 0) as u32);
    put(6, assert_hits().wrapping_sub(before));
    vTaskEndScheduler();
}

extern "C" fn buf005_second_writer(_arg: *mut c_void) {
    // Step 2: a second writer sends.
    let before = assert_hits();
    put(7, send_bytes(stream(), &[0x33], 0) as u32);
    put(8, assert_hits().wrapping_sub(before));
}

extern "C" fn buf005_second_reader(_arg: *mut c_void) {
    let before = assert_hits();
    put(9, receive_one(0));
    put(10, assert_hits().wrapping_sub(before));
}

fn run_buf005() {
    spawn(Some(buf005_reader), c"reader", 4);
    spawn(Some(buf005_writer), c"writer", 3);
    spawn(Some(buf005_second_writer), c"writer2", 2);
    spawn(Some(buf005_second_reader), c"reader2", 1);
    vTaskStartScheduler();
    assert_eq!(get(3), 1, "the single writer could not send");
    assert_eq!(get(0), 0x11, "the single reader did not receive the byte");
    assert_eq!(get(4), 0, "the single writer and reader ran the assertion hook");
    assert_eq!(get(8), 1, "the second writer did not run the assertion hook");
    assert_eq!(get(7), 0, "the second writer stored a byte");
    assert_eq!(get(10), 1, "the second reader did not run the assertion hook");
    assert_eq!(get(9), 0xFFFF, "the second reader took a byte");
    assert_eq!(get(5), 1);
    assert_eq!(get(6), 0);
    assert_eq!(
        get(1),
        0x22,
        "the reader received something other than the first writer's byte"
    );
}

/// STD-BUF-005: One writer and one reader
/// @relation(SRS-BUF-005)
#[test]
fn std_buf_005_stream_buffer_second_writer_runs_the_assertion_hook() {
    let _guard = test_lock();
    clear_records();
    new_stream(8, 1);
    run_buf005();
}

/// STD-BUF-005: One writer and one reader
/// @relation(SRS-BUF-005)
#[test]
fn std_buf_005_message_buffer_second_writer_runs_the_assertion_hook() {
    let _guard = test_lock();
    clear_records();
    let buffer = xMessageBufferCreate(16);
    assert!(!buffer.is_null());
    STREAM.store(buffer, Ordering::SeqCst);
    run_buf005();
}

extern "C" fn buf006_reader(_arg: *mut c_void) {
    // Step 1: block on the empty buffer.
    put(0, receive_one(portMAX_DELAY));
    put(1, 1);
    // Let the writer fill the buffer and block.
    vTaskDelay(2);
    // Step 2: make space.
    put(2, get(5));
    put(3, receive_one(0));
    put(4, xTaskGetTickCount());
}

extern "C" fn buf006_writer(_arg: *mut c_void) {
    put(6, get(1));
    put(7, send_bytes(stream(), &[0x41], 0) as u32);
    put(8, get(1));
    send_bytes(stream(), &[1, 2, 3, 4], 0);
    put(9, send_bytes(stream(), &[5], portMAX_DELAY) as u32);
    put(5, 1);
    put(10, xTaskGetTickCount());
    vTaskEndScheduler();
}

/// STD-BUF-006: Buffer wait completion
/// @relation(SRS-BUF-006)
#[test]
fn std_buf_006_each_blocked_call_completes_on_the_counterpart_operation() {
    let _guard = test_lock();
    clear_records();
    new_stream(4, 1);
    spawn(Some(buf006_reader), c"reader", 3);
    spawn(Some(buf006_writer), c"writer", 2);
    vTaskStartScheduler();
    assert_eq!(get(6), 0, "the reader returned before the send");
    assert_eq!(get(7), 1);
    assert_eq!(get(8), 1, "the blocked reader did not complete when the writer sent");
    assert_eq!(get(0), 0x41);
    assert_eq!(get(2), 0, "the writer returned before the reader made space");
    assert_eq!(get(3), 1);
    assert_eq!(get(5), 1, "the blocked writer did not complete");
    assert_eq!(get(9), 1);
    assert_eq!(
        get(10),
        get(4),
        "the writer did not complete on the tick the reader made space"
    );
}

extern "C" fn buf006_isr_reader(_arg: *mut c_void) {
    put(0, receive_one(portMAX_DELAY));
    put(1, 1);
}

extern "C" fn buf006_isr_writer(_arg: *mut c_void) {
    vTaskDelay(2);
    send_bytes(stream(), &[1, 2, 3], 0);
    put(2, send_bytes(stream(), &[5], portMAX_DELAY) as u32);
    put(3, 1);
}

extern "C" fn buf006_interrupts(_arg: *mut c_void) {
    // An interrupt writer wakes the task reader.
    let mut woken: BaseType_t = pdFALSE;
    let byte = [0x42u8];
    vPortSimulateInterruptEnter();
    put(
        4,
        xStreamBufferSendFromISR(stream(), byte.as_ptr().cast(), 1, &mut woken) as u32,
    );
    put(5, get(1));
    vPortSimulateInterruptExit();
    put(6, get(1));
    put(7, woken as u32);
    // With no reader waiting, a send from an interrupt reports no woken task.
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    xStreamBufferSendFromISR(stream(), byte.as_ptr().cast(), 1, &mut woken);
    vPortSimulateInterruptExit();
    put(8, woken as u32);
    // The writer task fills the buffer and blocks. An interrupt reader then makes space.
    vTaskDelay(4);
    put(9, get(3));
    let mut woken: BaseType_t = pdFALSE;
    let mut out = [0u8; 1];
    vPortSimulateInterruptEnter();
    put(
        10,
        xStreamBufferReceiveFromISR(stream(), out.as_mut_ptr().cast(), 1, &mut woken) as u32,
    );
    put(11, get(3) | (u32::from(out[0]) << 8) | ((woken as u32) << 16));
    vPortSimulateInterruptExit();
    put(9, get(9) | (get(3) << 8));
    vTaskEndScheduler();
}

/// STD-BUF-006: Buffer wait completion
/// @relation(SRS-BUF-006)
#[test]
fn std_buf_006_interrupt_operations_complete_task_waits_without_blocking() {
    let _guard = test_lock();
    clear_records();
    new_stream(4, 1);
    spawn(Some(buf006_isr_reader), c"reader", 3);
    spawn(Some(buf006_isr_writer), c"writer", 2);
    spawn(Some(buf006_interrupts), c"irq", 1);
    vTaskStartScheduler();
    assert_eq!(get(4), 1, "the send from the interrupt stored no byte");
    assert_eq!(get(5), 0, "the reader ran inside the interrupt");
    assert_eq!(get(6), 1, "the reader did not complete after the interrupt writer sent");
    assert_eq!(get(0), 0x42);
    assert_eq!(
        get(7),
        pdTRUE as u32,
        "the interrupt send did not report the woken reader"
    );
    assert_eq!(get(8), pdFALSE as u32);
    assert_eq!(get(10), 1, "the receive from the interrupt took no byte");
    assert_eq!(
        get(11),
        (0x42 << 8) | ((pdTRUE as u32) << 16),
        "the interrupt receive ran the writer early, took the wrong byte, or did not report the woken writer"
    );
    assert_eq!(
        get(9),
        1 << 8,
        "the writer did not complete after the interrupt reader made space"
    );
    assert_eq!(get(2), 1);
}
