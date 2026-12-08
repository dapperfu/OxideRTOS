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

/// Next order number handed out by `mark`.
static ORDER: AtomicI64 = AtomicI64::new(0);
/// Second object used by a case, for example a start signal.
static AUX: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
/// Task that another test task resumes or samples.
static PEER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

fn aux() -> SemaphoreHandle_t {
    AUX.load(Ordering::SeqCst)
}

fn peer() -> TaskHandle_t {
    PEER.load(Ordering::SeqCst)
}

/// Store the next order number in a slot. This stands in for a pin edge on the analyzer.
fn mark(slot: usize) {
    put(slot, ORDER.fetch_add(1, Ordering::SeqCst));
}

fn blocked(task: TaskHandle_t) -> i64 {
    i64::from(eTaskGetState(task) == eTaskState::eBlocked)
}

extern "C" fn sem_003_taker(_arg: *mut c_void) {
    put(0, i64::from(xSemaphoreTake(sem(), 10)));
    mark(1);
    put(2, i64::from(xTaskGetTickCount()));
    vTaskSuspend(core::ptr::null_mut());
}

extern "C" fn sem_003_giver(_arg: *mut c_void) {
    xPortSysTickHandler();
    xPortSysTickHandler();
    put(3, blocked(peer()));
    put(4, get(0));
    mark(5);
    put(6, i64::from(xSemaphoreGive(sem())));
    mark(7);
    put(8, i64::from(xSemaphoreGive(sem())));
    put(9, i64::from(xSemaphoreGive(sem())));
    put(10, i64::from(xSemaphoreTake(sem(), 0)));
    put(11, i64::from(xSemaphoreTake(sem(), 0)));
    vTaskEndScheduler();
}

/// STD-SEM-003: Take and give
/// @relation(SRS-SEM-003)
#[test]
fn std_sem_003_take_and_give() {
    let _guard = test_lock();
    clear_results();
    SEM.store(xSemaphoreCreateBinary(), Ordering::SeqCst);
    assert!(!sem().is_null());
    PEER.store(spawn(sem_003_taker, c"taker", 2), Ordering::SeqCst);
    spawn(sem_003_giver, c"giver", 1);
    vTaskStartScheduler();
    assert_eq!(get(3), 1, "the taker is blocked before the give");
    assert_eq!(get(4), UNSET, "the take has not returned before the give");
    assert_eq!(get(6), i64::from(pdPASS), "the give passes");
    assert_eq!(get(0), i64::from(pdPASS), "the blocked take passes");
    assert!(get(5) < get(1) && get(1) < get(7), "the taker runs on the give");
    assert_eq!(get(2), 2, "the take ends at the give, before its 10 tick timeout");
    assert_eq!(get(8), i64::from(pdPASS), "a give of the empty semaphore passes");
    assert_eq!(
        get(9),
        i64::from(errQUEUE_FULL),
        "a give of an available binary semaphore fails"
    );
    assert_eq!(get(10), i64::from(pdPASS), "the semaphore is still available");
    assert_eq!(get(11), i64::from(errQUEUE_EMPTY), "the semaphore holds one give only");
}

extern "C" fn sem_003_mutex_waiter(_arg: *mut c_void) {
    let _ = xSemaphoreTake(aux(), portMAX_DELAY);
    put(0, i64::from(xSemaphoreTake(sem(), 0)));
    put(1, i64::from(xSemaphoreTake(sem(), portMAX_DELAY)));
    mark(2);
    put(3, i64::from(xSemaphoreGive(sem())));
    vTaskSuspend(core::ptr::null_mut());
}

extern "C" fn sem_003_mutex_holder(_arg: *mut c_void) {
    put(4, i64::from(xSemaphoreTake(sem(), 0)));
    let _ = xSemaphoreGive(aux());
    put(5, blocked(peer()));
    put(6, get(1));
    mark(7);
    put(8, i64::from(xSemaphoreGive(sem())));
    mark(9);
    put(10, i64::from(xSemaphoreTake(sem(), 0)));
    put(11, i64::from(xSemaphoreGive(sem())));
    vTaskEndScheduler();
}

/// STD-SEM-003: Take and give (a mutex)
/// @relation(SRS-SEM-003)
#[test]
fn std_sem_003_take_and_give_a_mutex() {
    let _guard = test_lock();
    clear_results();
    SEM.store(xSemaphoreCreateMutex(), Ordering::SeqCst);
    AUX.store(xSemaphoreCreateBinary(), Ordering::SeqCst);
    assert!(!sem().is_null() && !aux().is_null());
    PEER.store(spawn(sem_003_mutex_waiter, c"waiter", 2), Ordering::SeqCst);
    spawn(sem_003_mutex_holder, c"holder", 1);
    vTaskStartScheduler();
    assert_eq!(get(4), i64::from(pdPASS), "the first take of the mutex passes");
    assert_eq!(
        get(0),
        i64::from(pdFAIL),
        "a take with no wait fails while another task holds it"
    );
    assert_eq!(get(5), 1, "the second taker is blocked");
    assert_eq!(get(6), UNSET, "the blocked take has not returned before the give");
    assert_eq!(get(8), i64::from(pdPASS), "the give passes");
    assert_eq!(get(1), i64::from(pdPASS), "the blocked take passes");
    assert!(get(7) < get(2) && get(2) < get(9), "the waiter runs on the give");
    assert_eq!(get(3), i64::from(pdPASS), "the waiter gives the mutex back");
    assert_eq!(get(10), i64::from(pdPASS), "the mutex can be taken again");
    assert_eq!(get(11), i64::from(pdPASS));
}

extern "C" fn sem_003_mutex_retaker(_arg: *mut c_void) {
    let asserts = ASSERT_HITS.load(Ordering::SeqCst);
    put(0, i64::from(xSemaphoreTake(sem(), 0)));
    put(1, i64::from(xSemaphoreTake(sem(), 0)));
    put(2, i64::from(xTaskGetTickCount()));
    put(3, i64::from(xSemaphoreTake(sem(), 2)));
    put(4, i64::from(xTaskGetTickCount()));
    put(5, i64::from(ASSERT_HITS.load(Ordering::SeqCst).wrapping_sub(asserts)));
    put(6, i64::from(xSemaphoreGive(sem())));
    put(7, i64::from(xSemaphoreTake(sem(), 0)));
    vTaskEndScheduler();
}

/// STD-SEM-003: Take and give (a take of a mutex that is not available times out)
/// @relation(SRS-SEM-003)
#[test]
fn std_sem_003_take_of_a_held_mutex_times_out() {
    let _guard = test_lock();
    clear_results();
    SEM.store(xSemaphoreCreateMutex(), Ordering::SeqCst);
    assert!(!sem().is_null());
    spawn(sem_003_mutex_retaker, c"retaker", 2);
    spawn(tick_task, c"tick", 1);
    vTaskStartScheduler();
    assert_eq!(get(0), i64::from(pdPASS), "the first take passes");
    assert_eq!(get(1), i64::from(pdFAIL), "a take with no wait fails at once");
    assert_eq!(get(3), i64::from(pdFAIL), "a take with a timeout fails");
    assert_eq!(get(4) - get(2), 2, "the failed take waits its 2 ticks");
    assert_eq!(get(5), 0, "a timed-out take does not run the assertion hook");
    assert_eq!(get(6), i64::from(pdPASS), "the holder gives the mutex");
    assert_eq!(get(7), i64::from(pdPASS), "the mutex can be taken again");
}

extern "C" fn sem_003_late_giver(_arg: *mut c_void) {
    vTaskSuspend(core::ptr::null_mut());
    xPortSysTickHandler();
    xPortSysTickHandler();
    put(0, i64::from(xSemaphoreGive(sem())));
    vTaskSuspend(core::ptr::null_mut());
}

extern "C" fn sem_003_twice_taker(_arg: *mut c_void) {
    put(1, i64::from(xSemaphoreTake(sem(), 2)));
    put(2, i64::from(xTaskGetTickCount()));
    put(3, i64::from(xSemaphoreTake(sem(), 3)));
    put(4, i64::from(xTaskGetTickCount()));
    vTaskEndScheduler();
}

extern "C" fn sem_003_resumer(_arg: *mut c_void) {
    vTaskResume(peer());
    tick_task(core::ptr::null_mut());
}

/// STD-SEM-003: Take and give (each take blocks up to its own tick count)
/// @relation(SRS-SEM-003)
#[test]
fn std_sem_003_each_take_blocks_up_to_its_own_tick_count() {
    let _guard = test_lock();
    clear_results();
    SEM.store(xSemaphoreCreateBinary(), Ordering::SeqCst);
    assert!(!sem().is_null());
    PEER.store(spawn(sem_003_late_giver, c"giver", 3), Ordering::SeqCst);
    spawn(sem_003_twice_taker, c"taker", 2);
    spawn(sem_003_resumer, c"resumer", 1);
    vTaskStartScheduler();
    assert_eq!(get(0), i64::from(pdPASS), "the give passes");
    assert_eq!(get(1), i64::from(pdPASS), "the first take gets the give");
    assert_eq!(get(2), 2);
    assert_eq!(get(3), i64::from(errQUEUE_EMPTY), "the second take fails");
    assert_eq!(get(4) - get(2), 3, "the second take waits its 3 ticks");
}

extern "C" fn sem_003_woken_taker(_arg: *mut c_void) {
    put(0, i64::from(xSemaphoreTake(aux(), portMAX_DELAY)));
    put(1, i64::from(xSemaphoreTake(sem(), 0)));
    put(2, i64::from(xSemaphoreTake(sem(), 0)));
    vTaskEndScheduler();
}

extern "C" fn sem_003_waker(_arg: *mut c_void) {
    let _ = xSemaphoreGive(aux());
}

/// STD-SEM-003: Take and give (a mutex is taken once, also after an earlier blocked take)
/// @relation(SRS-SEM-003)
#[test]
fn std_sem_003_mutex_is_taken_once_after_an_earlier_blocked_take() {
    let _guard = test_lock();
    clear_results();
    SEM.store(xSemaphoreCreateMutex(), Ordering::SeqCst);
    AUX.store(xSemaphoreCreateBinary(), Ordering::SeqCst);
    assert!(!sem().is_null() && !aux().is_null());
    spawn(sem_003_woken_taker, c"taker", 2);
    spawn(sem_003_waker, c"waker", 1);
    vTaskStartScheduler();
    assert_eq!(get(0), i64::from(pdPASS), "the blocked take passes on the give");
    assert_eq!(get(1), i64::from(pdPASS), "the first take of the mutex passes");
    assert_eq!(
        get(2),
        i64::from(pdFAIL),
        "the mutex is not available for a second take"
    );
}

extern "C" fn sem_004_task(_arg: *mut c_void) {
    put(0, i64::from(xSemaphoreGive(sem())));
    put(1, i64::from(xSemaphoreGive(sem())));
    put(2, i64::from(xSemaphoreGive(sem())));
    put(3, i64::from(xSemaphoreTake(sem(), 0)));
    put(4, i64::from(xSemaphoreTake(sem(), 0)));
    put(5, i64::from(xTaskGetTickCount()));
    put(6, i64::from(xSemaphoreTake(sem(), 3)));
    put(7, i64::from(xTaskGetTickCount()));
    vTaskEndScheduler();
}

/// STD-SEM-004: Counting semaphore maximum
/// @relation(SRS-SEM-004)
#[test]
fn std_sem_004_counting_semaphore_maximum() {
    let _guard = test_lock();
    clear_results();
    SEM.store(xSemaphoreCreateCounting(2, 0), Ordering::SeqCst);
    assert!(!sem().is_null());
    WATCHED.store(spawn(sem_004_task, c"counter", 2), Ordering::SeqCst);
    spawn(tick_task, c"tick", 1);
    vTaskStartScheduler();
    assert_eq!(get(0), i64::from(pdPASS), "the first give passes");
    assert_eq!(get(1), i64::from(pdPASS), "the second give passes");
    assert_eq!(get(2), i64::from(errQUEUE_FULL), "the third give fails");
    assert_eq!(get(3), i64::from(pdPASS), "a take passes");
    assert_eq!(
        get(4),
        i64::from(pdPASS),
        "the count stopped at 2, so a second take passes"
    );
    assert_eq!(get(6), i64::from(errQUEUE_EMPTY), "a take at count zero fails");
    assert_eq!(get(7) - get(5), 3, "a take at count zero blocks for the timeout");
    assert_eq!(get(SEEN_BLOCKED), 3, "the task is blocked during those ticks");
}

extern "C" fn sem_004_initial_count_task(_arg: *mut c_void) {
    put(0, i64::from(xSemaphoreTake(sem(), 0)));
    put(1, i64::from(xSemaphoreTake(sem(), 0)));
    put(2, i64::from(xSemaphoreGive(sem())));
    put(3, i64::from(xSemaphoreGive(sem())));
    put(4, i64::from(xSemaphoreGive(sem())));
    put(5, i64::from(xSemaphoreGive(sem())));
    put(6, i64::from(xSemaphoreGive(aux())));
    put(7, i64::from(xSemaphoreTake(aux(), 0)));
    put(8, i64::from(xSemaphoreGive(aux())));
    put(9, i64::from(xSemaphoreGive(aux())));
    vTaskEndScheduler();
}

/// STD-SEM-004: Counting semaphore maximum (initial counts and static storage)
/// @relation(SRS-SEM-004)
#[test]
fn std_sem_004_counting_semaphore_maximum_with_initial_counts() {
    let _guard = test_lock();
    clear_results();
    let mut storage = StaticQueue_t { bytes: [0; 768] };
    SEM.store(xSemaphoreCreateCountingStatic(3, 1, &mut storage), Ordering::SeqCst);
    AUX.store(xSemaphoreCreateCounting(2, 2), Ordering::SeqCst);
    assert!(!sem().is_null() && !aux().is_null());
    spawn(sem_004_initial_count_task, c"counter", 2);
    vTaskStartScheduler();
    assert_eq!(get(0), i64::from(pdPASS), "the initial count of 1 allows one take");
    assert_eq!(
        get(1),
        i64::from(errQUEUE_EMPTY),
        "a take with no wait fails at count zero"
    );
    assert_eq!(get(2), i64::from(pdPASS));
    assert_eq!(get(3), i64::from(pdPASS));
    assert_eq!(get(4), i64::from(pdPASS), "three gives fit under the maximum of 3");
    assert_eq!(get(5), i64::from(errQUEUE_FULL), "the fourth give fails");
    assert_eq!(
        get(6),
        i64::from(errQUEUE_FULL),
        "a give at an initial count equal to the maximum fails"
    );
    assert_eq!(get(7), i64::from(pdPASS));
    assert_eq!(get(8), i64::from(pdPASS), "a give passes again after a take");
    assert_eq!(get(9), i64::from(errQUEUE_FULL));
}

/// Binary semaphore for the interrupt contrast.
static BINARY: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

fn binary() -> SemaphoreHandle_t {
    BINARY.load(Ordering::SeqCst)
}

extern "C" fn sem_005_other(_arg: *mut c_void) {
    let _ = xSemaphoreTake(aux(), portMAX_DELAY);
    put(0, i64::from(xSemaphoreGive(sem())));
    put(1, i64::from(xSemaphoreTake(sem(), 0)));
    put(2, i64::from(xSemaphoreTake(binary(), portMAX_DELAY)));
    mark(3);
    vTaskSuspend(core::ptr::null_mut());
}

extern "C" fn sem_005_owner(_arg: *mut c_void) {
    put(4, i64::from(xSemaphoreTake(sem(), 0)));
    let _ = xSemaphoreGive(aux());

    let asserts = ASSERT_HITS.load(Ordering::SeqCst);
    let mut woken = pdFALSE;
    vPortSimulateInterruptEnter();
    put(5, i64::from(xSemaphoreGiveFromISR(sem(), &mut woken)));
    vPortSimulateInterruptExit();
    put(6, i64::from(ASSERT_HITS.load(Ordering::SeqCst).wrapping_sub(asserts)));
    put(7, blocked(peer()));
    put(8, i64::from(xSemaphoreGive(sem())));
    put(9, i64::from(xSemaphoreGive(sem())));

    let ticks = xTaskGetTickCount();
    let mut woken = pdFALSE;
    vPortSimulateInterruptEnter();
    mark(10);
    put(11, i64::from(xSemaphoreGiveFromISR(binary(), &mut woken)));
    put(12, i64::from(woken));
    put(13, get(3));
    put(14, i64::from(xSemaphoreGiveFromISR(binary(), &mut woken)));
    put(15, i64::from(xTaskGetTickCount().wrapping_sub(ticks)));
    vPortSimulateInterruptExit();
    mark(17);
    vTaskEndScheduler();
}

/// STD-SEM-005: Mutex give only by the owner
/// @relation(SRS-SEM-005)
#[test]
fn std_sem_005_mutex_give_only_by_the_owner() {
    let _guard = test_lock();
    clear_results();
    SEM.store(xSemaphoreCreateMutex(), Ordering::SeqCst);
    AUX.store(xSemaphoreCreateBinary(), Ordering::SeqCst);
    BINARY.store(xSemaphoreCreateBinary(), Ordering::SeqCst);
    assert!(!sem().is_null() && !aux().is_null() && !binary().is_null());
    PEER.store(spawn(sem_005_other, c"other", 2), Ordering::SeqCst);
    spawn(sem_005_owner, c"owner", 1);
    vTaskStartScheduler();
    assert_eq!(get(4), i64::from(pdPASS), "the owner takes the mutex");
    assert_eq!(get(0), i64::from(pdFAIL), "the other task cannot give the mutex");
    assert_eq!(get(1), i64::from(pdFAIL), "the mutex is still held after that give");
    assert_eq!(
        get(5),
        i64::from(pdFAIL),
        "the interrupt give of the mutex is not accepted"
    );
    assert_eq!(get(6), 1, "the interrupt give of the mutex runs the assertion hook");
    assert_eq!(get(8), i64::from(pdPASS), "the owner give passes");
    assert_eq!(get(9), i64::from(pdFAIL), "the mutex was held until the owner give");
    assert_eq!(get(7), 1, "the waiter is blocked on the binary semaphore");
    assert_eq!(
        get(11),
        i64::from(pdPASS),
        "the interrupt give of the binary semaphore passes"
    );
    assert_eq!(get(12), i64::from(pdTRUE), "the interrupt give reports the woken task");
    assert_eq!(get(13), UNSET, "the waiter does not run inside the interrupt");
    assert_eq!(get(2), i64::from(pdPASS), "the waiter gets the semaphore");
    assert!(
        get(10) < get(3) && get(3) < get(17),
        "the waiter runs when the interrupt ends"
    );
    assert_eq!(
        get(14),
        i64::from(errQUEUE_FULL),
        "an interrupt give of an available semaphore fails"
    );
    assert_eq!(get(15), 0, "the interrupt gives do not block");
}

extern "C" fn sem_006_other(_arg: *mut c_void) {
    let _ = xSemaphoreTake(aux(), portMAX_DELAY);
    let asserts = ASSERT_HITS.load(Ordering::SeqCst);
    put(0, i64::from(xSemaphoreTakeRecursive(sem(), 0)));
    put(1, i64::from(xSemaphoreGiveRecursive(sem())));
    put(2, i64::from(ASSERT_HITS.load(Ordering::SeqCst).wrapping_sub(asserts)));
    put(3, i64::from(xSemaphoreTakeRecursive(sem(), portMAX_DELAY)));
    mark(4);
    put(5, i64::from(xSemaphoreGiveRecursive(sem())));
    put(6, i64::from(xSemaphoreGiveRecursive(sem())));
    vTaskSuspend(core::ptr::null_mut());
}

extern "C" fn sem_006_owner(_arg: *mut c_void) {
    put(7, i64::from(xSemaphoreTakeRecursive(sem(), 0)));
    put(8, i64::from(xSemaphoreTakeRecursive(sem(), 0)));
    let _ = xSemaphoreGive(aux());
    put(9, i64::from(xSemaphoreGiveRecursive(sem())));
    put(10, blocked(peer()));
    put(11, get(3));
    mark(12);
    put(13, i64::from(xSemaphoreGiveRecursive(sem())));
    mark(14);
    vTaskEndScheduler();
}

/// STD-SEM-006: Recursive mutex nesting
/// @relation(SRS-SEM-006)
#[test]
fn std_sem_006_recursive_mutex_nesting() {
    let _guard = test_lock();
    clear_results();
    SEM.store(xSemaphoreCreateRecursiveMutex(), Ordering::SeqCst);
    AUX.store(xSemaphoreCreateBinary(), Ordering::SeqCst);
    assert!(!sem().is_null() && !aux().is_null());
    PEER.store(spawn(sem_006_other, c"other", 2), Ordering::SeqCst);
    spawn(sem_006_owner, c"owner", 1);
    vTaskStartScheduler();
    assert_eq!(get(7), i64::from(pdPASS), "the owner takes the mutex");
    assert_eq!(get(8), i64::from(pdPASS), "the owner takes the mutex a second time");
    assert_eq!(get(0), i64::from(pdFAIL), "a non-owner take returns the failure result");
    assert_eq!(get(1), i64::from(pdFAIL), "a non-owner give returns the failure result");
    assert_eq!(get(2), 0, "a non-owner recursive give does not run the assertion hook");
    assert_eq!(get(9), i64::from(pdPASS), "the first give passes");
    assert_eq!(get(10), 1, "the other task is still blocked after one give");
    assert_eq!(get(11), UNSET, "the other take has not returned after one give");
    assert_eq!(get(13), i64::from(pdPASS), "the second give passes");
    assert_eq!(get(3), i64::from(pdPASS), "the other task takes the mutex");
    assert!(
        get(12) < get(4) && get(4) < get(14),
        "the other task runs on the second give"
    );
    assert_eq!(get(5), i64::from(pdPASS), "the new owner gives the mutex");
    assert_eq!(get(6), i64::from(pdFAIL), "a give without a matching take fails");
}

extern "C" fn sem_006_woken_owner(_arg: *mut c_void) {
    put(0, i64::from(xSemaphoreTake(aux(), portMAX_DELAY)));
    put(1, i64::from(xSemaphoreTakeRecursive(sem(), 0)));
    put(2, i64::from(xSemaphoreTakeRecursive(sem(), 0)));
    put(3, i64::from(xSemaphoreTakeRecursive(sem(), 0)));
    put(4, i64::from(xSemaphoreGiveRecursive(sem())));
    put(5, i64::from(xSemaphoreGiveRecursive(sem())));
    put(6, i64::from(xSemaphoreGiveRecursive(sem())));
    put(7, i64::from(xSemaphoreGiveRecursive(sem())));
    vTaskEndScheduler();
}

extern "C" fn sem_006_waker(_arg: *mut c_void) {
    let _ = xSemaphoreGive(aux());
}

/// STD-SEM-006: Recursive mutex nesting (the count of takes, also after an earlier blocked take)
/// @relation(SRS-SEM-006)
#[test]
fn std_sem_006_recursive_mutex_counts_every_nested_take() {
    let _guard = test_lock();
    clear_results();
    let mut storage = StaticQueue_t { bytes: [0; 768] };
    SEM.store(xSemaphoreCreateRecursiveMutexStatic(&mut storage), Ordering::SeqCst);
    AUX.store(xSemaphoreCreateBinary(), Ordering::SeqCst);
    assert!(!sem().is_null() && !aux().is_null());
    spawn(sem_006_woken_owner, c"owner", 2);
    spawn(sem_006_waker, c"waker", 1);
    vTaskStartScheduler();
    assert_eq!(get(0), i64::from(pdPASS));
    assert_eq!(get(1), i64::from(pdPASS), "the first take passes");
    assert_eq!(get(2), i64::from(pdPASS), "the second take passes");
    assert_eq!(get(3), i64::from(pdPASS), "the third take passes");
    assert_eq!(get(4), i64::from(pdPASS), "the first give passes");
    assert_eq!(get(5), i64::from(pdPASS), "the second give passes");
    assert_eq!(get(6), i64::from(pdPASS), "the third give passes");
    assert_eq!(get(7), i64::from(pdFAIL), "the mutex was released by the third give");
}
