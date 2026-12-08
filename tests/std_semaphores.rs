//! Host development checks for the semaphore and mutex services.
//!
//! These checks are written from the Software Test Description cases STD-SEM-*.
//! They run on the hosted build. They do not replace the bench procedure and they
//! are not qualification evidence. Where a case uses a pin and an analyzer to show
//! order over time, these checks record order and tick counts in atomics.

use core::sync::atomic::Ordering;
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
