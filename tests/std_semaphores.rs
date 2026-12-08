//! Host development checks for the semaphore and mutex services.
//!
//! These checks are written from the Software Test Description cases STD-SEM-*.
//! They run on the hosted build. They do not replace the bench procedure and they
//! are not qualification evidence. Where a case uses a pin and an analyzer to show
//! order over time, these checks record order and tick counts in atomics.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicI64, AtomicPtr, Ordering};
use oxide_rtos::*;

/// Create until the heap is used up. Returns the number created and the growth of the
/// malloc-failed hook count.
fn create_until_null(create: extern "C" fn() -> SemaphoreHandle_t) -> (u32, u32) {
    let before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    let mut made = 0u32;
    while made < 4096 && !create().is_null() {
        made += 1;
    }
    (made, MALLOC_FAIL_HITS.load(Ordering::SeqCst).wrapping_sub(before))
}

/// STD-SEM-001-01: Create a binary semaphore
/// @relation(LLR-SEM-001-01)
#[test]
fn std_sem_001_01_create_a_binary_semaphore() {
    let _guard = test_lock();
    let handle = xSemaphoreCreateBinary();
    assert!(!handle.is_null());
}

/// STD-SEM-001-01: Create a binary semaphore (creation fails when no memory is left)
/// @relation(LLR-SEM-001-01)
#[test]
fn std_sem_001_01_binary_creation_without_memory_returns_null() {
    let _guard = test_lock();
    let (made, hook_runs) = create_until_null(xSemaphoreCreateBinary);
    assert!(made > 0 && made < 4096);
    assert!(hook_runs >= 1);
}

/// True when the handle points into the caller-provided storage.
fn in_storage(handle: SemaphoreHandle_t, storage: &StaticQueue_t) -> bool {
    let start = storage as *const StaticQueue_t as usize;
    let at = handle as usize;
    at >= start && at < start + core::mem::size_of::<StaticQueue_t>()
}

/// STD-SEM-001-02: Create a static binary semaphore
/// @relation(LLR-SEM-001-02)
#[test]
fn std_sem_001_02_create_a_static_binary_semaphore() {
    let _guard = test_lock();
    let mut storage = StaticQueue_t { bytes: [0; 768] };
    let hook_before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    let heap_before = xPortGetFreeHeapSize();
    let handle = xSemaphoreCreateBinaryStatic(&mut storage);
    assert!(!handle.is_null());
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hook_before);
    assert_eq!(xPortGetFreeHeapSize(), heap_before);
    assert!(in_storage(handle, &storage));
}

/// STD-SEM-001-02: Create a static binary semaphore (no storage provided)
/// @relation(LLR-SEM-001-02)
#[test]
fn std_sem_001_02_static_binary_without_storage_returns_null() {
    let _guard = test_lock();
    let hook_before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    assert!(xSemaphoreCreateBinaryStatic(core::ptr::null_mut()).is_null());
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hook_before);
}

/// STD-SEM-001-03: Create a counting semaphore
/// @relation(LLR-SEM-001-03)
#[test]
fn std_sem_001_03_create_a_counting_semaphore() {
    let _guard = test_lock();
    let handle = xSemaphoreCreateCounting(3, 1);
    assert!(!handle.is_null());
}

extern "C" fn counting_3_1() -> SemaphoreHandle_t {
    xSemaphoreCreateCounting(3, 1)
}

/// STD-SEM-001-03: Create a counting semaphore (creation fails when no memory is left)
/// @relation(LLR-SEM-001-03)
#[test]
fn std_sem_001_03_counting_creation_without_memory_returns_null() {
    let _guard = test_lock();
    let (made, hook_runs) = create_until_null(counting_3_1);
    assert!(made > 0 && made < 4096);
    assert!(hook_runs >= 1);
}

/// STD-SEM-001-04: Create a static counting semaphore
/// @relation(LLR-SEM-001-04)
#[test]
fn std_sem_001_04_create_a_static_counting_semaphore() {
    let _guard = test_lock();
    let mut storage = StaticQueue_t { bytes: [0; 768] };
    let hook_before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    let heap_before = xPortGetFreeHeapSize();
    let handle = xSemaphoreCreateCountingStatic(3, 1, &mut storage);
    assert!(!handle.is_null());
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hook_before);
    assert_eq!(xPortGetFreeHeapSize(), heap_before);
    assert!(in_storage(handle, &storage));
}

/// STD-SEM-001-04: Create a static counting semaphore (no storage provided)
/// @relation(LLR-SEM-001-04)
#[test]
fn std_sem_001_04_static_counting_without_storage_returns_null() {
    let _guard = test_lock();
    let hook_before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    assert!(xSemaphoreCreateCountingStatic(3, 1, core::ptr::null_mut()).is_null());
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hook_before);
}

/// STD-SEM-001-05: Create a mutex
/// @relation(LLR-SEM-001-05)
#[test]
fn std_sem_001_05_create_a_mutex() {
    let _guard = test_lock();
    let handle = xSemaphoreCreateMutex();
    assert!(!handle.is_null());
}

/// STD-SEM-001-05: Create a mutex (creation fails when no memory is left)
/// @relation(LLR-SEM-001-05)
#[test]
fn std_sem_001_05_mutex_creation_without_memory_returns_null() {
    let _guard = test_lock();
    let (made, hook_runs) = create_until_null(xSemaphoreCreateMutex);
    assert!(made > 0 && made < 4096);
    assert!(hook_runs >= 1);
}

/// STD-SEM-001-06: Create a static mutex
/// @relation(LLR-SEM-001-06)
#[test]
fn std_sem_001_06_create_a_static_mutex() {
    let _guard = test_lock();
    let mut storage = StaticQueue_t { bytes: [0; 768] };
    let hook_before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    let heap_before = xPortGetFreeHeapSize();
    let handle = xSemaphoreCreateMutexStatic(&mut storage);
    assert!(!handle.is_null());
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hook_before);
    assert_eq!(xPortGetFreeHeapSize(), heap_before);
    assert!(in_storage(handle, &storage));
}

/// STD-SEM-001-06: Create a static mutex (no storage provided)
/// @relation(LLR-SEM-001-06)
#[test]
fn std_sem_001_06_static_mutex_without_storage_returns_null() {
    let _guard = test_lock();
    let hook_before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    assert!(xSemaphoreCreateMutexStatic(core::ptr::null_mut()).is_null());
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hook_before);
}

/// STD-SEM-001-07: Create a recursive mutex
/// @relation(LLR-SEM-001-07)
#[test]
fn std_sem_001_07_create_a_recursive_mutex() {
    let _guard = test_lock();
    let handle = xSemaphoreCreateRecursiveMutex();
    assert!(!handle.is_null());
}

/// STD-SEM-001-07: Create a recursive mutex (creation fails when no memory is left)
/// @relation(LLR-SEM-001-07)
#[test]
fn std_sem_001_07_recursive_mutex_creation_without_memory_returns_null() {
    let _guard = test_lock();
    let (made, hook_runs) = create_until_null(xSemaphoreCreateRecursiveMutex);
    assert!(made > 0 && made < 4096);
    assert!(hook_runs >= 1);
}

/// STD-SEM-001-08: Create a static recursive mutex
/// @relation(LLR-SEM-001-08)
#[test]
fn std_sem_001_08_create_a_static_recursive_mutex() {
    let _guard = test_lock();
    let mut storage = StaticQueue_t { bytes: [0; 768] };
    let hook_before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    let heap_before = xPortGetFreeHeapSize();
    let handle = xSemaphoreCreateRecursiveMutexStatic(&mut storage);
    assert!(!handle.is_null());
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hook_before);
    assert_eq!(xPortGetFreeHeapSize(), heap_before);
    assert!(in_storage(handle, &storage));
}

/// STD-SEM-001-08: Create a static recursive mutex (no storage provided)
/// @relation(LLR-SEM-001-08)
#[test]
fn std_sem_001_08_static_recursive_mutex_without_storage_returns_null() {
    let _guard = test_lock();
    let hook_before = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    assert!(xSemaphoreCreateRecursiveMutexStatic(core::ptr::null_mut()).is_null());
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hook_before);
}

/// Value of a result slot that no task has written.
const UNSET: i64 = -1;
/// Most ticks the tick task makes before it stops a case that did not finish.
const TICK_LIMIT: u32 = 64;
/// Slot that counts the ticks before which the watched task was seen blocked.
const SEEN_BLOCKED: usize = 23;

/// Result slots written by the test tasks and read after the scheduler returns.
static RESULT: [AtomicI64; 24] = [const { AtomicI64::new(UNSET) }; 24];
/// Semaphore or mutex under test.
static SEM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
/// Task whose state the tick task samples before each tick.
static WATCHED: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

fn clear_results() {
    for slot in &RESULT {
        slot.store(UNSET, Ordering::SeqCst);
    }
    SEM.store(core::ptr::null_mut(), Ordering::SeqCst);
    WATCHED.store(core::ptr::null_mut(), Ordering::SeqCst);
}

fn put(slot: usize, value: i64) {
    RESULT[slot].store(value, Ordering::SeqCst);
}

fn get(slot: usize) -> i64 {
    RESULT[slot].load(Ordering::SeqCst)
}

fn sem() -> SemaphoreHandle_t {
    SEM.load(Ordering::SeqCst)
}

fn spawn(entry: extern "C" fn(*mut c_void), label: &CStr, priority: UBaseType_t) -> TaskHandle_t {
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    let code = xTaskCreate(
        Some(entry),
        label.as_ptr(),
        2048,
        core::ptr::null_mut(),
        priority,
        &mut handle,
    );
    assert_eq!(code, pdPASS);
    handle
}

/// Lowest test task. It stands in for the tick interrupt of the bench.
extern "C" fn tick_task(_arg: *mut c_void) {
    put(SEEN_BLOCKED, 0);
    for _ in 0..TICK_LIMIT {
        let watched = WATCHED.load(Ordering::SeqCst);
        if !watched.is_null() && eTaskGetState(watched) == eTaskState::eBlocked {
            put(SEEN_BLOCKED, get(SEEN_BLOCKED) + 1);
        }
        xPortSysTickHandler();
    }
    vTaskEndScheduler();
}

extern "C" fn sem_002_taker(_arg: *mut c_void) {
    put(0, i64::from(xTaskGetTickCount()));
    put(1, i64::from(xSemaphoreTake(sem(), 3)));
    put(2, i64::from(xTaskGetTickCount()));
    put(3, i64::from(xSemaphoreGive(sem())));
    put(4, i64::from(xSemaphoreTake(sem(), 3)));
    put(5, i64::from(xTaskGetTickCount()));
    vTaskEndScheduler();
}

/// STD-SEM-002: Binary semaphore starts empty
/// @relation(SRS-SEM-002)
#[test]
fn std_sem_002_binary_semaphore_starts_empty() {
    let _guard = test_lock();
    clear_results();
    SEM.store(xSemaphoreCreateBinary(), Ordering::SeqCst);
    assert!(!sem().is_null());
    WATCHED.store(spawn(sem_002_taker, c"taker", 2), Ordering::SeqCst);
    spawn(tick_task, c"tick", 1);
    vTaskStartScheduler();
    assert_eq!(get(1), i64::from(errQUEUE_EMPTY), "the first take fails");
    assert_eq!(get(2) - get(0), 3, "the first take waits 3 ticks");
    assert_eq!(get(SEEN_BLOCKED), 3, "the taker is blocked during those ticks");
    assert_eq!(get(3), i64::from(pdPASS), "the give passes");
    assert_eq!(get(4), i64::from(pdPASS), "the take after the give passes");
    assert_eq!(get(5), get(2), "the take after the give does not block");
}

/// STD-SEM-002: Binary semaphore starts empty (before the scheduler starts)
/// @relation(SRS-SEM-002)
#[test]
fn std_sem_002_binary_semaphore_starts_empty_before_scheduler_start() {
    let _guard = test_lock();
    let handle = xSemaphoreCreateBinary();
    assert!(!handle.is_null());
    assert_eq!(xSemaphoreTake(handle, 0), errQUEUE_EMPTY);
    assert_eq!(xSemaphoreGive(handle), pdPASS);
    assert_eq!(xSemaphoreTake(handle, 0), pdPASS);
}
