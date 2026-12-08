//! Host development checks for the Kernel CSC, written from the Software Test Description
//! (`reqs/std/kernel.sdoc`).
//!
//! These checks run on the hosted build. They do not replace the bench procedure of the
//! Software Test Description, and they are not qualification evidence. Where a case uses
//! GPIO pins and a logic analyzer, these checks record tick counts and hook counts in
//! atomics instead. The toggling interrupt of a case is the tick source, entered through
//! `xPortSysTickHandler`.

use core::cell::UnsafeCell;
use core::ffi::{c_char, c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    configCHECK_FOR_STACK_OVERFLOW, configMAX_PRIORITIES, configTOTAL_HEAP_SIZE, configUSE_IDLE_HOOK,
    configUSE_MALLOC_FAILED_HOOK, configUSE_TICK_HOOK, configUSE_TIMERS, pdFALSE, pdPASS, pdTRUE, pvPortMalloc,
    set_asserts, set_preemption, taskDISABLE_INTERRUPTS, taskENABLE_INTERRUPTS, test_lock, uxTaskGetNumberOfTasks,
    uxTaskPriorityGet, vPortFree, vTaskDelay, vTaskEndScheduler, vTaskEnterCritical, vTaskExitCritical, vTaskResume,
    vTaskStartScheduler, vTaskSuspend, vTaskSuspendAll, xPortGetFreeHeapSize, xPortSysTickHandler, xTaskCreate,
    xTaskCreateStatic, xTaskGetCurrentTaskHandle, xTaskGetIdleTaskHandle, xTaskGetTickCount, xTaskGetTickCountFromISR,
    xTaskResumeAll, xTimerCreate, xTimerStart, StackType_t, StaticTask_t, TaskHandle_t, TimerHandle_t, UBaseType_t,
    ASSERT_HITS, IDLE_HITS, IDLE_HOOK_TASK, MALLOC_FAIL_HITS, OVERFLOW_HITS, TICK_HITS, TICK_HOOK_TICK,
};

const SLOTS: usize = 16;

/// Values a task records for the test function to judge after the scheduler returns.
static REC: [AtomicU32; SLOTS] = [const { AtomicU32::new(0) }; SLOTS];

/// Handle of the higher-priority task of a case.
static HIGH: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
/// Times the higher-priority task of a case has run. This stands in for its pin.
static HIGH_RUNS: AtomicU32 = AtomicU32::new(0);
/// Task handle a timer callback stored.
static CALLBACK_TASK: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

fn clear_records() {
    for slot in &REC {
        slot.store(u32::MAX, Ordering::SeqCst);
    }
    HIGH.store(core::ptr::null_mut(), Ordering::SeqCst);
    HIGH_RUNS.store(0, Ordering::SeqCst);
    CALLBACK_TASK.store(core::ptr::null_mut(), Ordering::SeqCst);
}

fn record(slot: usize, value: u32) {
    REC[slot].store(value, Ordering::SeqCst);
}

fn recorded(slot: usize) -> u32 {
    REC[slot].load(Ordering::SeqCst)
}

fn name(text: &CStr) -> *const c_char {
    text.as_ptr()
}

fn spawn(code: extern "C" fn(*mut c_void), text: &CStr, priority: UBaseType_t) -> TaskHandle_t {
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    let code = xTaskCreate(
        Some(code),
        name(text),
        2048,
        core::ptr::null_mut(),
        priority,
        &mut handle,
    );
    assert_eq!(code, pdPASS);
    handle
}

/// Raise the toggling interrupt `count` times.
fn raise_interrupt(count: u32) {
    for _ in 0..count {
        xPortSysTickHandler();
    }
}

fn idle_hits() -> u32 {
    IDLE_HITS.load(Ordering::SeqCst)
}

fn tick_hits() -> u32 {
    TICK_HITS.load(Ordering::SeqCst)
}

extern "C" fn nested_critical_task(_arg: *mut c_void) {
    let ticks = xTaskGetTickCount();
    let hits = tick_hits();
    raise_interrupt(1);
    record(0, xTaskGetTickCount().wrapping_sub(ticks));
    record(1, tick_hits().wrapping_sub(hits));

    vTaskEnterCritical();
    let ticks = xTaskGetTickCount();
    let hits = tick_hits();
    raise_interrupt(3);
    record(2, xTaskGetTickCount().wrapping_sub(ticks));
    record(3, tick_hits().wrapping_sub(hits));

    vTaskEnterCritical();
    vTaskExitCritical();
    raise_interrupt(3);
    record(4, xTaskGetTickCount().wrapping_sub(ticks));
    record(5, tick_hits().wrapping_sub(hits));

    vTaskExitCritical();
    record(6, u32::from(xTaskGetTickCount() != ticks));
    let ticks = xTaskGetTickCount();
    let hits = tick_hits();
    raise_interrupt(1);
    record(7, xTaskGetTickCount().wrapping_sub(ticks));
    record(8, tick_hits().wrapping_sub(hits));
    vTaskEndScheduler();
}

/// STD-KRN-001: Nested critical section
/// @relation(SRS-KRN-001)
#[test]
fn std_krn_001_nested_critical_section() {
    let _guard = test_lock();
    clear_records();
    spawn(nested_critical_task, c"nest", 1);
    vTaskStartScheduler();
    // Before the first enter the interrupt is served.
    assert_eq!(recorded(0), 1);
    assert_eq!(recorded(1), 1);
    // The toggle stops at the first enter.
    assert_eq!(recorded(2), 0);
    assert_eq!(recorded(3), 0);
    // It stays stopped after the inner exit.
    assert_eq!(recorded(4), 0);
    assert_eq!(recorded(5), 0);
    // It resumes after the outer exit.
    assert_eq!(recorded(6), 1);
    assert_eq!(recorded(7), 1);
    assert_eq!(recorded(8), 1);
}

extern "C" fn unmatched_exit_task(_arg: *mut c_void) {
    taskDISABLE_INTERRUPTS();
    let ticks = xTaskGetTickCount();
    vTaskExitCritical();
    raise_interrupt(2);
    record(0, xTaskGetTickCount().wrapping_sub(ticks));
    taskENABLE_INTERRUPTS();
    record(1, u32::from(xTaskGetTickCount() != ticks));
    vTaskEndScheduler();
}

/// STD-KRN-001: Nested critical section
/// @relation(SRS-KRN-001)
///
/// Abnormal input: an exit that matches no enter leaves interrupts masked.
#[test]
fn std_krn_001_exit_without_enter_does_not_unmask() {
    let _guard = test_lock();
    clear_records();
    spawn(unmatched_exit_task, c"stray", 1);
    vTaskStartScheduler();
    assert_eq!(recorded(0), 0);
    assert_eq!(recorded(1), 1);
}

extern "C" fn interrupt_macro_task(_arg: *mut c_void) {
    let ticks = xTaskGetTickCount();
    let hits = tick_hits();
    raise_interrupt(1);
    record(0, xTaskGetTickCount().wrapping_sub(ticks));
    record(1, tick_hits().wrapping_sub(hits));

    taskDISABLE_INTERRUPTS();
    let ticks = xTaskGetTickCount();
    let hits = tick_hits();
    raise_interrupt(3);
    record(2, xTaskGetTickCount().wrapping_sub(ticks));
    record(3, tick_hits().wrapping_sub(hits));

    taskENABLE_INTERRUPTS();
    record(4, u32::from(xTaskGetTickCount() != ticks));
    let ticks = xTaskGetTickCount();
    let hits = tick_hits();
    raise_interrupt(1);
    record(5, xTaskGetTickCount().wrapping_sub(ticks));
    record(6, tick_hits().wrapping_sub(hits));

    // The mask does not nest: one enable ends two disables.
    taskDISABLE_INTERRUPTS();
    taskDISABLE_INTERRUPTS();
    taskENABLE_INTERRUPTS();
    let ticks = xTaskGetTickCount();
    raise_interrupt(1);
    record(7, xTaskGetTickCount().wrapping_sub(ticks));
    vTaskEndScheduler();
}

/// STD-KRN-002: Interrupt enable macros
/// @relation(SRS-KRN-002)
#[test]
fn std_krn_002_interrupt_enable_macros() {
    let _guard = test_lock();
    clear_records();
    spawn(interrupt_macro_task, c"mask", 1);
    vTaskStartScheduler();
    // The interrupt is served before the disable.
    assert_eq!(recorded(0), 1);
    assert_eq!(recorded(1), 1);
    // taskDISABLE_INTERRUPTS stops the toggle for the whole disabled interval.
    assert_eq!(recorded(2), 0);
    assert_eq!(recorded(3), 0);
    // taskENABLE_INTERRUPTS resumes it.
    assert_eq!(recorded(4), 1);
    assert_eq!(recorded(5), 1);
    assert_eq!(recorded(6), 1);
    assert_eq!(recorded(7), 1);
}

extern "C" fn waiting_high_task(_arg: *mut c_void) {
    loop {
        vTaskSuspend(core::ptr::null_mut());
        HIGH_RUNS.fetch_add(1, Ordering::SeqCst);
    }
}

fn high_runs() -> u32 {
    HIGH_RUNS.load(Ordering::SeqCst)
}

extern "C" fn suspend_all_task(_arg: *mut c_void) {
    let high = HIGH.load(Ordering::SeqCst) as TaskHandle_t;

    // Step 1: suspend scheduling. Step 2: ready the higher-priority task.
    let hits = tick_hits();
    vTaskSuspendAll();
    vTaskResume(high);
    raise_interrupt(3);
    record(0, tick_hits().wrapping_sub(hits));
    record(1, high_runs());
    // Step 3: resume and record the return.
    let code = xTaskResumeAll();
    record(2, high_runs());
    record(3, code as u32);

    // Boundary: the suspension nests. Only the outermost resume switches.
    vTaskSuspendAll();
    vTaskSuspendAll();
    vTaskResume(high);
    let inner = xTaskResumeAll();
    record(4, inner as u32);
    record(5, high_runs());
    let outer = xTaskResumeAll();
    record(6, outer as u32);
    record(7, high_runs());

    // No higher-priority task became ready: no switch is required.
    vTaskSuspendAll();
    let idle = xTaskResumeAll();
    record(8, idle as u32);
    record(9, high_runs());
    vTaskEndScheduler();
}

/// STD-KRN-003: Suspend and resume scheduling
/// @relation(SRS-KRN-003)
#[test]
fn std_krn_003_suspend_and_resume_scheduling() {
    let _guard = test_lock();
    clear_records();
    let high = spawn(waiting_high_task, c"high", 3);
    HIGH.store(high, Ordering::SeqCst);
    spawn(suspend_all_task, c"low", 1);
    vTaskStartScheduler();
    // The tick pin continues during the suspend.
    assert_eq!(recorded(0), 3);
    // The higher-priority pin stays low until xTaskResumeAll, then asserts.
    assert_eq!(recorded(1), 0);
    assert_eq!(recorded(2), 1);
    // xTaskResumeAll returns pdTRUE when it switches to that task.
    assert_eq!(recorded(3), pdTRUE as u32);
    // A nested resume does not switch and returns pdFALSE. The outermost one switches.
    assert_eq!(recorded(4), pdFALSE as u32);
    assert_eq!(recorded(5), 1);
    assert_eq!(recorded(6), pdTRUE as u32);
    assert_eq!(recorded(7), 2);
    // With no higher-priority task ready the return is pdFALSE.
    assert_eq!(recorded(8), pdFALSE as u32);
    assert_eq!(recorded(9), 2);
}

extern "C" fn idle_observer_task(_arg: *mut c_void) {
    // The idle task exists once the scheduler has started.
    let idle = xTaskGetIdleTaskHandle();
    record(0, u32::from(!idle.is_null() && idle != xTaskGetCurrentTaskHandle()));
    record(1, uxTaskGetNumberOfTasks() as u32);

    // Step 1: block every application task and capture the idle hook.
    let hits = idle_hits();
    vTaskDelay(5);
    record(2, u32::from(idle_hits() != hits));

    // Step 2: a higher-priority task is ready and spins. Capture again.
    let hits = idle_hits();
    let mut spins = 0;
    for _ in 0..50 {
        raise_interrupt(1);
        spins += 1;
    }
    record(3, spins);
    record(4, idle_hits().wrapping_sub(hits));
    vTaskEndScheduler();
}

fn check_idle_task_case() {
    assert_eq!(uxTaskGetNumberOfTasks(), 0);
    spawn(idle_observer_task, c"app", 1);
    assert_eq!(uxTaskGetNumberOfTasks(), 1);
    vTaskStartScheduler();
    // The scheduler start created the idle task (and the timer task when timers are on).
    assert_eq!(recorded(0), 1);
    assert_eq!(recorded(1), 2 + configUSE_TIMERS);
    // First run: the idle-hook pin toggles while no application task is ready.
    assert_eq!(recorded(2), 1);
    // Second run: the task pin stays high and the idle-hook pin stays low.
    assert_eq!(recorded(3), 50);
    assert_eq!(recorded(4), 0);
}

/// STD-KRN-004: Idle task
/// @relation(SRS-KRN-004)
#[test]
fn std_krn_004_idle_task() {
    let _guard = test_lock();
    clear_records();
    check_idle_task_case();
}

/// STD-KRN-004: Idle task
/// @relation(SRS-KRN-004)
///
/// The same case with configUSE_PREEMPTION at 0: the idle task gives the processor back
/// when the application task is ready again.
#[test]
fn std_krn_004_idle_task_without_preemption() {
    let _guard = test_lock();
    clear_records();
    set_preemption(false);
    check_idle_task_case();
}

extern "C" fn handle_storing_callback(_timer: TimerHandle_t) {
    CALLBACK_TASK.store(xTaskGetCurrentTaskHandle(), Ordering::SeqCst);
    record(0, 1);
}

extern "C" fn timer_starting_task(_arg: *mut c_void) {
    record(1, uxTaskGetNumberOfTasks() as u32);
    let timer = xTimerCreate(
        name(c"once"),
        2,
        pdFALSE,
        core::ptr::null_mut(),
        Some(handle_storing_callback),
    );
    record(2, u32::from(!timer.is_null() && xTimerStart(timer, 0) == pdPASS));
    vTaskDelay(5);
    let callback_task = CALLBACK_TASK.load(Ordering::SeqCst) as TaskHandle_t;
    record(3, u32::from(callback_task == xTaskGetCurrentTaskHandle()));
    record(4, u32::from(callback_task == xTaskGetIdleTaskHandle()));
    vTaskEndScheduler();
}

/// STD-KRN-005: Timer task is created
/// @relation(SRS-KRN-005)
#[test]
fn std_krn_005_timer_task_is_created() {
    let _guard = test_lock();
    clear_records();
    assert_eq!(configUSE_TIMERS, 1);
    let app = spawn(timer_starting_task, c"app", 1);
    let before = uxTaskGetNumberOfTasks() as u32;
    assert_eq!(before, 1);
    vTaskStartScheduler();
    // The timer was started and its callback ran.
    assert_eq!(recorded(2), 1);
    assert_eq!(recorded(0), 1);
    // The callback handle is a task that did not exist as an application task before the start.
    let callback_task = CALLBACK_TASK.load(Ordering::SeqCst) as TaskHandle_t;
    assert!(!callback_task.is_null());
    assert_ne!(callback_task, app);
    assert_eq!(recorded(3), 0);
    assert_eq!(recorded(4), 0);
    // The scheduler start added the idle task and the timer service task.
    assert_eq!(recorded(1), before + 2);
}

const GUARD_WORDS: usize = 64;
const OVERFLOW_STACK_WORDS: usize = 2048;

/// Storage for the task that overflows. The task stack starts `GUARD_WORDS` above the
/// start of `words`, so the words the task writes past its stack belong to this test.
struct OverflowStore {
    tcb: UnsafeCell<StaticTask_t>,
    words: UnsafeCell<[StackType_t; GUARD_WORDS + OVERFLOW_STACK_WORDS]>,
}

// SAFETY: the test holds the kernel test lock, and only the one task writes the store.
unsafe impl Sync for OverflowStore {}

static OVERFLOW_STORE: OverflowStore = OverflowStore {
    tcb: UnsafeCell::new(StaticTask_t { bytes: [0; 768] }),
    words: UnsafeCell::new([0; GUARD_WORDS + OVERFLOW_STACK_WORDS]),
};

fn overflow_hits() -> u32 {
    OVERFLOW_HITS.load(Ordering::SeqCst)
}

extern "C" fn overflowing_task(_arg: *mut c_void) {
    // The task is switched out and in with its stack intact.
    let hits = overflow_hits();
    vTaskDelay(1);
    record(0, overflow_hits().wrapping_sub(hits));

    // Step 1: overflow the stack. Write from inside the stack down past its end.
    let words = OVERFLOW_STORE.words.get().cast::<StackType_t>();
    for index in (GUARD_WORDS - 8)..(GUARD_WORDS + 8) {
        // SAFETY: the indexes are inside `OVERFLOW_STORE.words`, far below the live frames.
        unsafe { words.add(index).write_volatile(0) };
    }
    record(1, overflow_hits().wrapping_sub(hits));
    vTaskDelay(1);
    record(2, overflow_hits().wrapping_sub(hits));
    vTaskEndScheduler();
}

/// STD-KRN-006-01: Stack-overflow hook
/// @relation(LLR-KRN-006-01)
///
/// The case names configCHECK_FOR_STACK_OVERFLOW set to 1. The hosted build has the fixed
/// value 2, so this check runs with 2.
#[test]
fn std_krn_006_01_stack_overflow_hook() {
    let _guard = test_lock();
    clear_records();
    assert_ne!(configCHECK_FOR_STACK_OVERFLOW, 0);
    // SAFETY: the stack starts inside the static store and has `OVERFLOW_STACK_WORDS` words.
    let stack = unsafe { OVERFLOW_STORE.words.get().cast::<StackType_t>().add(GUARD_WORDS) };
    let handle = xTaskCreateStatic(
        Some(overflowing_task),
        name(c"deep"),
        OVERFLOW_STACK_WORDS as u32,
        core::ptr::null_mut(),
        1,
        stack,
        OVERFLOW_STORE.tcb.get(),
    );
    assert!(!handle.is_null());
    vTaskStartScheduler();
    // The hook does not run before the overflow.
    assert_eq!(recorded(0), 0);
    assert_eq!(recorded(1), 0);
    // The hook runs after the overflow.
    assert_ne!(recorded(2), 0);
    assert_ne!(recorded(2), u32::MAX);
}

extern "C" fn blocking_task(_arg: *mut c_void) {
    // Step 1: block application tasks. Step 2: capture the idle hook.
    let hits = idle_hits();
    IDLE_HOOK_TASK.store(core::ptr::null_mut(), Ordering::SeqCst);
    vTaskDelay(3);
    record(0, u32::from(idle_hits() != hits));
    let hook_task = IDLE_HOOK_TASK.load(Ordering::SeqCst) as TaskHandle_t;
    record(
        1,
        u32::from(!hook_task.is_null() && hook_task == xTaskGetIdleTaskHandle()),
    );
    vTaskEndScheduler();
}

/// STD-KRN-006-02: Idle hook
/// @relation(LLR-KRN-006-02)
#[test]
fn std_krn_006_02_idle_hook() {
    let _guard = test_lock();
    clear_records();
    assert_eq!(configUSE_IDLE_HOOK, 1);
    spawn(blocking_task, c"app", 1);
    let hits = idle_hits();
    vTaskStartScheduler();
    // The idle-hook pin toggles while no application task is ready.
    assert_eq!(recorded(0), 1);
    assert_ne!(idle_hits(), hits);
    // The hook runs from the idle task.
    assert_eq!(recorded(1), 1);
}

const TICK_EDGES: usize = 10;

extern "C" fn tick_edge_task(_arg: *mut c_void) {
    let hits = tick_hits();
    let asserts = ASSERT_HITS.load(Ordering::SeqCst);
    // Step 1: capture ten tick-hook edges. Each edge is stamped with the tick count the hook read.
    for edge in 0..TICK_EDGES {
        let before = tick_hits();
        raise_interrupt(1);
        if tick_hits().wrapping_sub(before) == 1 {
            record(edge, TICK_HOOK_TICK.load(Ordering::SeqCst));
        }
    }
    record(TICK_EDGES, tick_hits().wrapping_sub(hits));
    record(TICK_EDGES + 1, ASSERT_HITS.load(Ordering::SeqCst).wrapping_sub(asserts));
    record(TICK_EDGES + 2, xTaskGetTickCount());
    vTaskEndScheduler();
}

/// STD-KRN-006-03: Tick hook
/// @relation(LLR-KRN-006-03)
#[test]
fn std_krn_006_03_tick_hook() {
    let _guard = test_lock();
    clear_records();
    assert_eq!(configUSE_TICK_HOOK, 1);
    spawn(tick_edge_task, c"edges", 1);
    vTaskStartScheduler();
    // One hook edge for each tick.
    assert_eq!(recorded(TICK_EDGES), TICK_EDGES as u32);
    // The spacing of the edges is one tick.
    for edge in 1..TICK_EDGES {
        assert_eq!(recorded(edge), recorded(edge - 1).wrapping_add(1));
    }
    assert_eq!(recorded(TICK_EDGES - 1), recorded(TICK_EDGES + 2));
    // The hook ran from tick processing: its interrupt-context service call was legal.
    assert_eq!(recorded(TICK_EDGES + 1), 0);
}

fn malloc_fail_hits() -> u32 {
    MALLOC_FAIL_HITS.load(Ordering::SeqCst)
}

/// STD-KRN-006-04: Malloc-failed hook
/// @relation(LLR-KRN-006-04)
#[test]
fn std_krn_006_04_malloc_failed_hook() {
    let _guard = test_lock();
    assert_eq!(configUSE_MALLOC_FAILED_HOOK, 1);
    let hits = malloc_fail_hits();
    // Step 1: allocate until pvPortMalloc returns null.
    let mut successes = 0;
    let mut exhausted = false;
    for _ in 0..=configTOTAL_HEAP_SIZE {
        let block = pvPortMalloc(1024);
        if block.is_null() {
            exhausted = true;
            break;
        }
        successes += 1;
        // The hook does not run on a success.
        assert_eq!(malloc_fail_hits(), hits);
    }
    assert!(exhausted);
    assert_ne!(successes, 0);
    // Step 2: the hook ran on the failing allocation.
    assert_eq!(malloc_fail_hits(), hits.wrapping_add(1));
    // The next pvPortMalloc on the exhausted heap runs the hook again.
    assert!(pvPortMalloc(1024).is_null());
    assert_eq!(malloc_fail_hits(), hits.wrapping_add(2));
}

/// STD-KRN-006-04: Malloc-failed hook
/// @relation(LLR-KRN-006-04)
///
/// Boundary input: a request for 0 bytes returns null, and the reference runs the hook for
/// every null return.
#[test]
fn std_krn_006_04_malloc_failed_hook_zero_size() {
    let _guard = test_lock();
    let hits = malloc_fail_hits();
    assert!(pvPortMalloc(0).is_null());
    assert_eq!(malloc_fail_hits(), hits.wrapping_add(1));
}

extern "C" fn never_started_task(_arg: *mut c_void) {}

fn assert_hits() -> u32 {
    ASSERT_HITS.load(Ordering::SeqCst)
}

/// STD-KRN-006-05: Assertion hook
/// @relation(LLR-KRN-006-05)
#[test]
fn std_krn_006_05_assertion_hook() {
    let _guard = test_lock();
    // Boundary: the highest legal priority passes the check, so the hook does not run.
    let hits = assert_hits();
    spawn(never_started_task, c"legal", (configMAX_PRIORITIES - 1) as UBaseType_t);
    assert_eq!(assert_hits(), hits);
    // Step 1: create the task at a priority equal to configMAX_PRIORITIES.
    let handle = spawn(never_started_task, c"high", configMAX_PRIORITIES as UBaseType_t);
    // Step 2: the assertion hook ran for that failed check.
    assert_eq!(assert_hits(), hits.wrapping_add(1));
    // The reference then caps the priority at the highest legal value.
    assert_eq!(uxTaskPriorityGet(handle), (configMAX_PRIORITIES - 1) as UBaseType_t);
}

/// STD-KRN-006-05: Assertion hook
/// @relation(LLR-KRN-006-05)
///
/// With configASSERT not enabled the same failed check does not call the hook.
#[test]
fn std_krn_006_05_assertion_hook_disabled() {
    let _guard = test_lock();
    set_asserts(false);
    let hits = assert_hits();
    spawn(never_started_task, c"high", configMAX_PRIORITIES as UBaseType_t);
    // A second failed check: an interrupt-context service called outside an interrupt.
    let _ = xTaskGetTickCountFromISR();
    assert_eq!(assert_hits(), hits);
}

extern "C" fn mask_gap_task(_arg: *mut c_void) {
    // Let the idle hook run once before the capture, so the pin is known to work.
    let idle = idle_hits();
    vTaskDelay(2);
    record(0, u32::from(idle_hits() != idle));

    // Step 1: enter a nested critical section. The gap spans several ticks.
    let idle = idle_hits();
    let malloc = malloc_fail_hits();
    let tick = tick_hits();
    vTaskEnterCritical();
    vTaskEnterCritical();
    raise_interrupt(4);
    vTaskExitCritical();
    raise_interrupt(4);
    // Step 2: capture the hook pins inside the mask gap.
    record(1, idle_hits().wrapping_sub(idle));
    record(2, malloc_fail_hits().wrapping_sub(malloc));
    record(3, tick_hits().wrapping_sub(tick));
    vTaskExitCritical();
    // Step 3: note whether the tick hook ran from tick processing once the gap ended.
    record(4, u32::from(tick_hits() != tick));
    vTaskEndScheduler();
}

/// STD-KRN-007: Hooks outside a mask interval
/// @relation(SRS-KRN-007)
///
/// SRS-KRN-007 is qualified by analysis and inspection. This check only runs the capture
/// procedure of the case on the hosted build. It records the hook counts across a nested
/// critical section that the application holds. It does not observe the mask intervals
/// inside kernel services.
#[test]
fn std_krn_007_hooks_outside_a_mask_interval() {
    let _guard = test_lock();
    clear_records();
    spawn(mask_gap_task, c"gap", 1);
    vTaskStartScheduler();
    assert_eq!(recorded(0), 1);
    // The idle-hook pin and the malloc-failed hook pin do not rise inside the mask gap.
    assert_eq!(recorded(1), 0);
    assert_eq!(recorded(2), 0);
    // The tick hook is labeled separately: it did not run inside the gap, and it ran from
    // tick processing after the outermost exit.
    assert_eq!(recorded(3), 0);
    assert_eq!(recorded(4), 1);
}

const HEAP_TRIALS: usize = 100;
const HEAP_BLOCK_BYTES: usize = 64;

/// Run the allocate-and-free pairs of the case with `outstanding` blocks already allocated.
fn heap_pairs_with_outstanding(outstanding: usize) {
    let _guard = test_lock();
    let mut held = [core::ptr::null_mut::<c_void>(); 32];
    for slot in held.iter_mut().take(outstanding) {
        *slot = pvPortMalloc(HEAP_BLOCK_BYTES);
        assert!(!slot.is_null());
    }
    let free_bytes = xPortGetFreeHeapSize();
    let fail_hits = malloc_fail_hits();
    for _ in 0..HEAP_TRIALS {
        // The heap has room, so the reference result is a non-null block.
        let block = pvPortMalloc(HEAP_BLOCK_BYTES);
        assert!(!block.is_null());
        assert!(!held[..outstanding].contains(&block));
        // The block is usable for the requested size.
        // SAFETY: `block` is a live allocation of `HEAP_BLOCK_BYTES` bytes.
        unsafe { block.cast::<u8>().write_bytes(0x5A, HEAP_BLOCK_BYTES) };
        vPortFree(block);
        // Each pair leaves the heap as it found it.
        assert_eq!(xPortGetFreeHeapSize(), free_bytes);
    }
    assert_eq!(malloc_fail_hits(), fail_hits);
    for slot in held.iter().take(outstanding) {
        vPortFree(*slot);
    }
}

/// STD-KRN-008: Heap service time
/// @relation(SRS-KRN-008)
///
/// Return values of 100 pairs with 2 blocks outstanding. The call-time maxima of the case
/// are bench measurements and are not taken on the hosted build.
#[test]
fn std_krn_008_heap_pairs_with_2_outstanding() {
    heap_pairs_with_outstanding(2);
}

/// STD-KRN-008: Heap service time
/// @relation(SRS-KRN-008)
///
/// Return values of 100 pairs with 32 blocks outstanding.
#[test]
fn std_krn_008_heap_pairs_with_32_outstanding() {
    heap_pairs_with_outstanding(32);
}

/// STD-KRN-008: Heap service time
/// @relation(SRS-KRN-008)
///
/// Null results: a request larger than the heap, and a request on an exhausted heap.
/// vPortFree accepts a null pointer.
#[test]
fn std_krn_008_heap_null_results() {
    let _guard = test_lock();
    assert!(pvPortMalloc(configTOTAL_HEAP_SIZE + 1).is_null());
    // A request the heap cannot hold in one block fails. It does not return a smaller block.
    let large = pvPortMalloc(configTOTAL_HEAP_SIZE - 1024);
    if !large.is_null() {
        // SAFETY: a non-null result is a live allocation of the requested size.
        unsafe { large.cast::<u8>().write_bytes(0x5A, configTOTAL_HEAP_SIZE - 1024) };
    }
    vPortFree(large);
    vPortFree(core::ptr::null_mut());
    let mut exhausted = false;
    for _ in 0..=configTOTAL_HEAP_SIZE {
        if pvPortMalloc(HEAP_BLOCK_BYTES).is_null() {
            exhausted = true;
            break;
        }
    }
    assert!(exhausted);
    assert!(pvPortMalloc(HEAP_BLOCK_BYTES).is_null());
}
