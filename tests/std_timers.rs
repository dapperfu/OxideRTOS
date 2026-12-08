//! Host development checks for the Timer CSC, written from the Software Test Description
//! (reqs/std/timers.sdoc, cases STD-TMR-*).
//!
//! These checks run on the hosted x86-64 build. They do not replace the bench procedure of the
//! Software Test Description and they are not qualification evidence. Where a case uses GPIO pins
//! and a logic analyzer, the callback order and tick counts are recorded in atomics instead.
//! Each check carries the trace marker of the requirement its case qualifies.

use core::ffi::{c_void, CStr};
use core::ptr;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    pdFALSE, pdPASS, pdTRUE, test_lock, vPortSimulateInterruptEnter, vPortSimulateInterruptExit, vTaskDelay,
    vTaskEndScheduler, vTaskStartScheduler, xTaskCreate, xTaskGetCurrentTaskHandle, xTaskGetHandle, xTaskGetTickCount,
    xTimerCreate, xTimerStart, BaseType_t, TaskFunction_t, TaskHandle_t, TickType_t, TimerHandle_t,
};

const SEQ: Ordering = Ordering::SeqCst;
const PINS: usize = 2;
const EDGES_KEPT: usize = 8;
const UNSET: BaseType_t = -99;

/// Timer handles of the case. The index is the callback pin.
static TIMERS: [AtomicPtr<c_void>; PINS] = [const { AtomicPtr::new(ptr::null_mut()) }; PINS];
/// Callback count for each pin.
static EDGES: [AtomicU32; PINS] = [const { AtomicU32::new(0) }; PINS];
/// Tick count at each callback of each pin.
static EDGE_TICK: [[AtomicU32; EDGES_KEPT]; PINS] = [const { [const { AtomicU32::new(0) }; EDGES_KEPT] }; PINS];
/// Task handle seen by the last callback of each pin.
static EDGE_TASK: [AtomicPtr<c_void>; PINS] = [const { AtomicPtr::new(ptr::null_mut()) }; PINS];
/// Callbacks that ran while the simulated interrupt was active.
static EDGES_IN_ISR: AtomicU32 = AtomicU32::new(0);
/// True between the simulated interrupt entry and exit.
static IN_ISR: AtomicBool = AtomicBool::new(false);
/// Return codes stored by the test application.
static CODES: [AtomicI32; 8] = [const { AtomicI32::new(UNSET) }; 8];
/// Counts and tick values stored by the test application.
static NOTES: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
/// Task handles stored by the test application.
static HANDLES: [AtomicPtr<c_void>; 4] = [const { AtomicPtr::new(ptr::null_mut()) }; 4];

const H_COMMANDER: usize = 0;
const H_TIMER_TASK: usize = 1;

fn clear_records() {
    for pin in 0..PINS {
        TIMERS[pin].store(ptr::null_mut(), SEQ);
        EDGES[pin].store(0, SEQ);
        EDGE_TASK[pin].store(ptr::null_mut(), SEQ);
        for slot in &EDGE_TICK[pin] {
            slot.store(0, SEQ);
        }
    }
    EDGES_IN_ISR.store(0, SEQ);
    IN_ISR.store(false, SEQ);
    for code in &CODES {
        code.store(UNSET, SEQ);
    }
    for note in &NOTES {
        note.store(0, SEQ);
    }
    for handle in &HANDLES {
        handle.store(ptr::null_mut(), SEQ);
    }
}

fn timer(pin: usize) -> TimerHandle_t {
    TIMERS[pin].load(SEQ)
}

fn edges(pin: usize) -> u32 {
    EDGES[pin].load(SEQ)
}

fn edge_tick(pin: usize, edge: usize) -> TickType_t {
    EDGE_TICK[pin][edge].load(SEQ)
}

fn code(slot: usize) -> BaseType_t {
    CODES[slot].load(SEQ)
}

fn note(slot: usize) -> u32 {
    NOTES[slot].load(SEQ)
}

fn spawn(entry: TaskFunction_t, name: &CStr, priority: u32) {
    let made = xTaskCreate(entry, name.as_ptr(), 2048, ptr::null_mut(), priority, ptr::null_mut());
    assert_eq!(made, pdPASS);
}

fn create(pin: usize, period: TickType_t, auto_reload: BaseType_t) {
    let handle = xTimerCreate(
        c"pin".as_ptr(),
        period,
        auto_reload,
        ptr::null_mut(),
        Some(pin_callback),
    );
    assert!(!handle.is_null());
    TIMERS[pin].store(handle, SEQ);
}

/// Timer callback of every case. It stands in for the callback pin of the bench.
extern "C" fn pin_callback(expired: TimerHandle_t) {
    for pin in 0..PINS {
        if TIMERS[pin].load(SEQ) == expired {
            let edge = EDGES[pin].fetch_add(1, SEQ) as usize;
            if edge < EDGES_KEPT {
                EDGE_TICK[pin][edge].store(xTaskGetTickCount(), SEQ);
            }
            EDGE_TASK[pin].store(xTaskGetCurrentTaskHandle(), SEQ);
            if IN_ISR.load(SEQ) {
                EDGES_IN_ISR.fetch_add(1, SEQ);
            }
        }
    }
}

fn record_task_handles() -> TaskHandle_t {
    let me = xTaskGetCurrentTaskHandle();
    HANDLES[H_COMMANDER].store(me, SEQ);
    HANDLES[H_TIMER_TASK].store(xTaskGetHandle(c"Tmr Svc".as_ptr()), SEQ);
    me
}

const TMR_001_PERIOD: TickType_t = 3;

extern "C" fn tmr_001_app(_arg: *mut c_void) {
    record_task_handles();
    // Step 1: start from a task.
    CODES[0].store(xTimerStart(timer(0), 0), SEQ);
    vTaskDelay(TMR_001_PERIOD + 1);
    NOTES[0].store(edges(0), SEQ);
    // Step 2: start from an interrupt. The reference header defines xTimerStartFromISR as this
    // generic command with tmrCOMMAND_START_FROM_ISR and the interrupt tick count.
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    IN_ISR.store(true, SEQ);
    CODES[1].store(
        oxide_rtos::xTimerGenericCommand(
            timer(1),
            oxide_rtos::tmrCOMMAND_START_FROM_ISR,
            oxide_rtos::xTaskGetTickCountFromISR(),
            &mut woken,
            0,
        ),
        SEQ,
    );
    CODES[2].store(woken, SEQ);
    NOTES[1].store(edges(1), SEQ);
    IN_ISR.store(false, SEQ);
    vPortSimulateInterruptExit();
    NOTES[2].store(xTaskGetTickCount(), SEQ);
    vTaskDelay(TMR_001_PERIOD + 1);
    vTaskEndScheduler();
}

/// STD-TMR-001: Callback runs on the timer task
/// @relation(SRS-TMR-001)
#[test]
fn std_tmr_001_callback_runs_on_the_timer_task() {
    let _guard = test_lock();
    clear_records();
    create(0, TMR_001_PERIOD, pdFALSE);
    create(1, TMR_001_PERIOD, pdFALSE);
    spawn(Some(tmr_001_app), c"app", 1);
    vTaskStartScheduler();

    let commander = HANDLES[H_COMMANDER].load(SEQ);
    let timer_task = HANDLES[H_TIMER_TASK].load(SEQ);
    assert!(!commander.is_null());
    assert!(!timer_task.is_null());
    assert_ne!(commander, timer_task);

    // Step 1: the callback of the task-started timer ran once, on the timer task.
    assert_eq!(code(0), pdPASS);
    assert_eq!(note(0), 1);
    assert_eq!(edges(0), 1);
    assert_ne!(EDGE_TASK[0].load(SEQ), commander);
    assert_eq!(EDGE_TASK[0].load(SEQ), timer_task);

    // Step 2: the callback of the interrupt-started timer ran once, on the timer task,
    // after the interrupt returned.
    assert_eq!(code(1), pdPASS);
    assert_eq!(code(2), pdTRUE);
    assert_eq!(note(1), 0);
    assert_eq!(EDGES_IN_ISR.load(SEQ), 0);
    assert_eq!(edges(1), 1);
    assert_ne!(EDGE_TASK[1].load(SEQ), commander);
    assert_eq!(EDGE_TASK[1].load(SEQ), timer_task);
    assert!(edge_tick(1, 0) > note(2));
}

/// STD-TMR-002: Timer creation
/// @relation(SRS-TMR-002)
#[test]
fn std_tmr_002_timer_creation() {
    let _guard = test_lock();
    clear_records();
    let storage_auto = Box::leak(Box::new(oxide_rtos::StaticTimer_t { bytes: [0; 256] }));
    let storage_once = Box::leak(Box::new(oxide_rtos::StaticTimer_t { bytes: [0; 256] }));

    let dynamic_auto = xTimerCreate(c"dyn-auto".as_ptr(), 10, pdTRUE, ptr::null_mut(), Some(pin_callback));
    let dynamic_once = xTimerCreate(c"dyn-once".as_ptr(), 10, pdFALSE, ptr::null_mut(), Some(pin_callback));

    let hook_before = oxide_rtos::MALLOC_FAIL_HITS.load(SEQ);
    let heap_before = oxide_rtos::xPortGetFreeHeapSize();
    let static_auto = oxide_rtos::xTimerCreateStatic(
        c"st-auto".as_ptr(),
        10,
        pdTRUE,
        ptr::null_mut(),
        Some(pin_callback),
        storage_auto,
    );
    let static_once = oxide_rtos::xTimerCreateStatic(
        c"st-once".as_ptr(),
        10,
        pdFALSE,
        ptr::null_mut(),
        Some(pin_callback),
        storage_once,
    );
    let hook_after = oxide_rtos::MALLOC_FAIL_HITS.load(SEQ);
    let heap_after = oxide_rtos::xPortGetFreeHeapSize();

    // Every handle is non-null.
    assert!(!dynamic_auto.is_null());
    assert!(!dynamic_once.is_null());
    assert!(!static_auto.is_null());
    assert!(!static_once.is_null());
    assert_ne!(dynamic_auto, dynamic_once);
    assert_ne!(static_auto, static_once);
    // The static calls do not run the malloc-failed hook and do not use the heap.
    assert_eq!(hook_after, hook_before);
    assert_eq!(heap_after, heap_before);
}

/// STD-TMR-002: Timer creation
/// @relation(SRS-TMR-002)
///
/// Abnormal input: a creation that cannot get memory returns a null handle.
#[test]
fn std_tmr_002_failed_creation_returns_a_null_handle() {
    let _guard = test_lock();
    clear_records();
    // Fill the heap so that no block large enough for a timer is left.
    for size in [4096usize, 256, 16] {
        for _ in 0..8192 {
            if oxide_rtos::pvPortMalloc(size).is_null() {
                break;
            }
        }
    }
    let hook_before = oxide_rtos::MALLOC_FAIL_HITS.load(SEQ);
    let auto = xTimerCreate(c"none".as_ptr(), 10, pdTRUE, ptr::null_mut(), Some(pin_callback));
    let once = xTimerCreate(c"none".as_ptr(), 10, pdFALSE, ptr::null_mut(), Some(pin_callback));
    assert!(auto.is_null());
    assert!(once.is_null());
    assert_eq!(oxide_rtos::MALLOC_FAIL_HITS.load(SEQ), hook_before + 2);

    // Static creation does not need the heap, so it still succeeds.
    let storage = Box::leak(Box::new(oxide_rtos::StaticTimer_t { bytes: [0; 256] }));
    let fixed = oxide_rtos::xTimerCreateStatic(
        c"fixed".as_ptr(),
        10,
        pdFALSE,
        ptr::null_mut(),
        Some(pin_callback),
        storage,
    );
    assert!(!fixed.is_null());
    assert_eq!(oxide_rtos::MALLOC_FAIL_HITS.load(SEQ), hook_before + 2);
}

const TMR_003_01_PERIOD: TickType_t = 5;

extern "C" fn tmr_003_01_app(_arg: *mut c_void) {
    // Step 1: the start was issued before the scheduler started. Capture the callback.
    vTaskDelay(TMR_003_01_PERIOD + 2);
    NOTES[0].store(edges(0), SEQ);
    // Step 2: start from a task.
    NOTES[1].store(xTaskGetTickCount(), SEQ);
    CODES[1].store(xTimerStart(timer(0), 0), SEQ);
    vTaskDelay(TMR_003_01_PERIOD - 1);
    NOTES[2].store(edges(0), SEQ);
    vTaskDelay(3);
    NOTES[3].store(edges(0), SEQ);
    // Interrupt Context is an applicable state: start from an interrupt.
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    CODES[2].store(oxide_rtos::xTimerStartFromISR(timer(0), &mut woken), SEQ);
    vPortSimulateInterruptExit();
    NOTES[4].store(xTaskGetTickCount(), SEQ);
    vTaskDelay(TMR_003_01_PERIOD + 2);
    vTaskEndScheduler();
}

/// STD-TMR-003-01: Start a timer
/// @relation(LLR-TMR-003-01)
#[test]
fn std_tmr_003_01_start_a_timer() {
    let _guard = test_lock();
    clear_records();
    create(0, TMR_003_01_PERIOD, pdFALSE);
    spawn(Some(tmr_003_01_app), c"app", 1);

    // Step 1: start before the scheduler starts. The command queue has room.
    assert_eq!(xTimerStart(timer(0), 0), pdPASS);
    assert_eq!(edges(0), 0);
    vTaskStartScheduler();

    // The callback came only after the scheduler was running, one period after tick 0,
    // which is when the queued start took effect.
    assert_eq!(note(0), 1);
    assert_eq!(edge_tick(0, 0), TMR_003_01_PERIOD);

    // Step 2: the start from a task returned pdPASS and its callback is one period later.
    assert_eq!(code(1), pdPASS);
    assert_eq!(note(2), 1);
    assert_eq!(note(3), 2);
    assert_eq!(edge_tick(0, 1), note(1) + TMR_003_01_PERIOD);

    // The start from an interrupt returned pdPASS and its callback is one period later.
    assert_eq!(code(2), pdPASS);
    assert_eq!(edges(0), 3);
    assert_eq!(edge_tick(0, 2), note(4) + TMR_003_01_PERIOD);
}

extern "C" fn tmr_003_01_full_queue_app(_arg: *mut c_void) {
    vTaskDelay(2 * TMR_003_01_PERIOD + 2);
    vTaskEndScheduler();
}

/// STD-TMR-003-01: Start a timer
/// @relation(LLR-TMR-003-01)
///
/// Boundary and abnormal inputs: the command queue has no room, and the handle is null.
#[test]
fn std_tmr_003_01_start_without_room_in_the_command_queue() {
    let _guard = test_lock();
    clear_records();
    create(0, TMR_003_01_PERIOD, pdFALSE);
    spawn(Some(tmr_003_01_full_queue_app), c"app", 1);
    let asserts_before = oxide_rtos::ASSERT_HITS.load(SEQ);

    // Before the scheduler starts nothing empties the queue: it has room for its length only.
    for _ in 0..oxide_rtos::config::configTIMER_QUEUE_LENGTH {
        assert_eq!(xTimerStart(timer(0), 0), pdPASS);
    }
    assert_eq!(xTimerStart(timer(0), 0), oxide_rtos::pdFAIL);
    // A block time is not used before the scheduler starts.
    assert_eq!(xTimerStart(timer(0), 5), oxide_rtos::pdFAIL);
    assert_eq!(xTimerStart(ptr::null_mut(), 0), oxide_rtos::pdFAIL);
    assert_eq!(oxide_rtos::ASSERT_HITS.load(SEQ), asserts_before);
    assert_eq!(edges(0), 0);

    vTaskStartScheduler();
    // The queued starts took effect at tick 0: one callback, one period later.
    assert_eq!(edges(0), 1);
    assert_eq!(edge_tick(0, 0), TMR_003_01_PERIOD);
}

const TMR_003_02_PERIOD: TickType_t = 3;

extern "C" fn tmr_003_02_app(_arg: *mut c_void) {
    // Step 1: start the timer. Pin 1 is a second timer that keeps running as the time reference.
    CODES[0].store(xTimerStart(timer(0), 0), SEQ);
    CODES[1].store(xTimerStart(timer(1), 0), SEQ);
    vTaskDelay(TMR_003_02_PERIOD + 1);
    NOTES[0].store(edges(0), SEQ);
    // Step 2: stop it before the next period and capture two further periods.
    CODES[2].store(oxide_rtos::xTimerStop(timer(0), 0), SEQ);
    NOTES[1].store(edges(1), SEQ);
    vTaskDelay(2 * TMR_003_02_PERIOD);
    NOTES[2].store(edges(0), SEQ);
    NOTES[3].store(edges(1), SEQ);
    // Interrupt Context is an applicable state: start again, then stop from an interrupt.
    CODES[3].store(xTimerStart(timer(0), 0), SEQ);
    vTaskDelay(TMR_003_02_PERIOD + 1);
    NOTES[4].store(edges(0), SEQ);
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    CODES[4].store(oxide_rtos::xTimerStopFromISR(timer(0), &mut woken), SEQ);
    vPortSimulateInterruptExit();
    vTaskDelay(2 * TMR_003_02_PERIOD);
    NOTES[5].store(edges(0), SEQ);
    // Abnormal input: a null handle.
    CODES[5].store(oxide_rtos::xTimerStop(ptr::null_mut(), 0), SEQ);
    vTaskEndScheduler();
}

/// STD-TMR-003-02: Stop a timer
/// @relation(LLR-TMR-003-02)
#[test]
fn std_tmr_003_02_stop_a_timer() {
    let _guard = test_lock();
    clear_records();
    create(0, TMR_003_02_PERIOD, pdTRUE);
    create(1, TMR_003_02_PERIOD, pdTRUE);
    spawn(Some(tmr_003_02_app), c"app", 1);
    vTaskStartScheduler();

    // The timer was started and its callback ran.
    assert_eq!(code(0), pdPASS);
    assert_eq!(code(1), pdPASS);
    assert_eq!(note(0), 1);
    // The stop returned pdPASS and no callback fell in the two further periods,
    // while the reference timer showed two periods passing.
    assert_eq!(code(2), pdPASS);
    assert_eq!(note(2), 1);
    assert_eq!(note(3), note(1) + 2);
    // The same holds for the stop from an interrupt.
    assert_eq!(code(3), pdPASS);
    assert_eq!(note(4), 2);
    assert_eq!(code(4), pdPASS);
    assert_eq!(note(5), 2);
    assert_eq!(edges(0), 2);
    // A null handle is not queued.
    assert_eq!(code(5), oxide_rtos::pdFAIL);
}

const TMR_003_03_PERIOD: TickType_t = 10;
const TMR_003_03_RESET_AFTER: TickType_t = 4;

extern "C" fn tmr_003_03_app(_arg: *mut c_void) {
    // Step 1: start the timer. The stored tick is the stimulus.
    NOTES[0].store(xTaskGetTickCount(), SEQ);
    CODES[0].store(xTimerStart(timer(0), 0), SEQ);
    // Step 2: reset it 4 ticks later.
    vTaskDelay(TMR_003_03_RESET_AFTER);
    NOTES[1].store(xTaskGetTickCount(), SEQ);
    CODES[1].store(oxide_rtos::xTimerReset(timer(0), 0), SEQ);
    // One tick after the period of the original start has passed.
    vTaskDelay(TMR_003_03_PERIOD - TMR_003_03_RESET_AFTER + 1);
    NOTES[2].store(edges(0), SEQ);
    vTaskDelay(TMR_003_03_RESET_AFTER);
    NOTES[3].store(edges(0), SEQ);
    // Interrupt Context is an applicable state: start again, then reset from an interrupt.
    CODES[2].store(xTimerStart(timer(0), 0), SEQ);
    vTaskDelay(TMR_003_03_RESET_AFTER);
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    CODES[3].store(oxide_rtos::xTimerResetFromISR(timer(0), &mut woken), SEQ);
    vPortSimulateInterruptExit();
    NOTES[4].store(xTaskGetTickCount(), SEQ);
    vTaskDelay(TMR_003_03_PERIOD + 1);
    // Abnormal input: a null handle.
    CODES[4].store(oxide_rtos::xTimerReset(ptr::null_mut(), 0), SEQ);
    vTaskEndScheduler();
}

/// STD-TMR-003-03: Reset a timer
/// @relation(LLR-TMR-003-03)
#[test]
fn std_tmr_003_03_reset_a_timer() {
    let _guard = test_lock();
    clear_records();
    create(0, TMR_003_03_PERIOD, pdFALSE);
    spawn(Some(tmr_003_03_app), c"app", 1);
    vTaskStartScheduler();

    assert_eq!(code(0), pdPASS);
    assert_eq!(code(1), pdPASS);
    assert_eq!(note(1), note(0) + TMR_003_03_RESET_AFTER);
    // No callback 10 ticks after the original start.
    assert_eq!(note(2), 0);
    // One callback, 10 ticks after the reset.
    assert_eq!(note(3), 1);
    assert_eq!(edge_tick(0, 0), note(1) + TMR_003_03_PERIOD);
    // The same holds for the reset from an interrupt.
    assert_eq!(code(2), pdPASS);
    assert_eq!(code(3), pdPASS);
    assert_eq!(edges(0), 2);
    assert_eq!(edge_tick(0, 1), note(4) + TMR_003_03_PERIOD);
    // A null handle is not queued.
    assert_eq!(code(4), oxide_rtos::pdFAIL);
}

const TMR_003_04_FIRST_PERIOD: TickType_t = 4;
const TMR_003_04_NEW_PERIOD: TickType_t = 8;
const TMR_003_04_ISR_PERIOD: TickType_t = 2;

extern "C" fn tmr_003_04_app(_arg: *mut c_void) {
    // Step 1: start the timer at 4 ticks.
    NOTES[0].store(xTaskGetTickCount(), SEQ);
    CODES[0].store(xTimerStart(timer(0), 0), SEQ);
    vTaskDelay(TMR_003_04_FIRST_PERIOD + 1);
    NOTES[1].store(edges(0), SEQ);
    // Step 2: change the period to 8 ticks and capture three callbacks in all.
    NOTES[2].store(xTaskGetTickCount(), SEQ);
    CODES[1].store(oxide_rtos::xTimerChangePeriod(timer(0), TMR_003_04_NEW_PERIOD, 0), SEQ);
    vTaskDelay(2 * TMR_003_04_NEW_PERIOD + 1);
    NOTES[3].store(edges(0), SEQ);
    // Interrupt Context is an applicable state: change the period from an interrupt.
    let mut woken: BaseType_t = pdFALSE;
    vPortSimulateInterruptEnter();
    CODES[2].store(
        oxide_rtos::xTimerChangePeriodFromISR(timer(0), TMR_003_04_ISR_PERIOD, &mut woken),
        SEQ,
    );
    vPortSimulateInterruptExit();
    NOTES[4].store(xTaskGetTickCount(), SEQ);
    vTaskDelay(2 * TMR_003_04_ISR_PERIOD + 1);
    NOTES[5].store(edges(0), SEQ);
    // Abnormal input: a null handle.
    CODES[3].store(
        oxide_rtos::xTimerChangePeriod(ptr::null_mut(), TMR_003_04_NEW_PERIOD, 0),
        SEQ,
    );
    vTaskEndScheduler();
}

/// STD-TMR-003-04: Change timer period
/// @relation(LLR-TMR-003-04)
#[test]
fn std_tmr_003_04_change_timer_period() {
    let _guard = test_lock();
    clear_records();
    create(0, TMR_003_04_FIRST_PERIOD, pdTRUE);
    spawn(Some(tmr_003_04_app), c"app", 1);
    vTaskStartScheduler();

    // The timer ran at 4 ticks before the change.
    assert_eq!(code(0), pdPASS);
    assert_eq!(note(1), 1);
    assert_eq!(edge_tick(0, 0), note(0) + TMR_003_04_FIRST_PERIOD);
    // The change returned pdPASS. Three callbacks were captured and the later spacing is 8 ticks.
    assert_eq!(code(1), pdPASS);
    assert_eq!(note(3), 3);
    assert_eq!(edge_tick(0, 1), note(2) + TMR_003_04_NEW_PERIOD);
    assert_eq!(edge_tick(0, 2) - edge_tick(0, 1), TMR_003_04_NEW_PERIOD);
    // The same holds for the change from an interrupt.
    assert_eq!(code(2), pdPASS);
    assert_eq!(note(5), 5);
    assert_eq!(edge_tick(0, 3), note(4) + TMR_003_04_ISR_PERIOD);
    assert_eq!(edge_tick(0, 4) - edge_tick(0, 3), TMR_003_04_ISR_PERIOD);
    // A null handle is not queued.
    assert_eq!(code(3), oxide_rtos::pdFAIL);
}

const TMR_003_05_PERIOD: TickType_t = 2;

extern "C" fn tmr_003_05_app(_arg: *mut c_void) {
    // Input: a running auto-reload timer. Pin 1 is a second timer that keeps running as the
    // time reference.
    CODES[0].store(xTimerStart(timer(0), 0), SEQ);
    CODES[1].store(xTimerStart(timer(1), 0), SEQ);
    vTaskDelay(TMR_003_05_PERIOD + 1);
    NOTES[0].store(edges(0), SEQ);
    NOTES[1].store(edges(1), SEQ);
    // Step 1: delete the timer. The handle is not used again.
    CODES[2].store(oxide_rtos::xTimerDelete(timer(0), 0), SEQ);
    // Step 2: capture three old periods.
    vTaskDelay(3 * TMR_003_05_PERIOD);
    NOTES[2].store(edges(0), SEQ);
    NOTES[3].store(edges(1), SEQ);
    // Abnormal input: a null handle.
    CODES[3].store(oxide_rtos::xTimerDelete(ptr::null_mut(), 0), SEQ);
    vTaskEndScheduler();
}

/// STD-TMR-003-05: Delete a timer
/// @relation(LLR-TMR-003-05)
#[test]
fn std_tmr_003_05_delete_a_timer() {
    let _guard = test_lock();
    clear_records();
    create(0, TMR_003_05_PERIOD, pdTRUE);
    create(1, TMR_003_05_PERIOD, pdTRUE);
    spawn(Some(tmr_003_05_app), c"app", 1);
    vTaskStartScheduler();

    // The timer was running.
    assert_eq!(code(0), pdPASS);
    assert_eq!(code(1), pdPASS);
    assert_eq!(note(0), 1);
    // The delete returned pdPASS and the callback did not run again in three old periods,
    // while the reference timer showed three periods passing.
    assert_eq!(code(2), pdPASS);
    assert_eq!(note(2), 1);
    assert_eq!(edges(0), 1);
    assert_eq!(note(3), note(1) + 3);
    // A null handle is not queued.
    assert_eq!(code(3), oxide_rtos::pdFAIL);
}

const TMR_004_PERIOD: TickType_t = 4;

extern "C" fn tmr_004_app(_arg: *mut c_void) {
    // Step 1: start both timers once. Pin 0 is auto-reload and pin 1 is one-shot.
    NOTES[0].store(xTaskGetTickCount(), SEQ);
    CODES[0].store(xTimerStart(timer(0), 0), SEQ);
    CODES[1].store(xTimerStart(timer(1), 0), SEQ);
    // Step 2: capture three periods.
    vTaskDelay(3 * TMR_004_PERIOD + 1);
    NOTES[1].store(edges(0), SEQ);
    NOTES[2].store(edges(1), SEQ);
    CODES[2].store(oxide_rtos::xTimerIsTimerActive(timer(0)), SEQ);
    CODES[3].store(oxide_rtos::xTimerIsTimerActive(timer(1)), SEQ);
    vTaskEndScheduler();
}

/// STD-TMR-004: One-shot and auto-reload
/// @relation(SRS-TMR-004)
#[test]
fn std_tmr_004_one_shot_and_auto_reload() {
    let _guard = test_lock();
    clear_records();
    create(0, TMR_004_PERIOD, pdTRUE);
    create(1, TMR_004_PERIOD, pdFALSE);
    spawn(Some(tmr_004_app), c"app", 1);
    vTaskStartScheduler();

    assert_eq!(code(0), pdPASS);
    assert_eq!(code(1), pdPASS);
    let started = note(0);
    // The auto-reload callback repeats at the period.
    assert_eq!(note(1), 3);
    assert_eq!(edge_tick(0, 0), started + TMR_004_PERIOD);
    assert_eq!(edge_tick(0, 1), started + 2 * TMR_004_PERIOD);
    assert_eq!(edge_tick(0, 2), started + 3 * TMR_004_PERIOD);
    // The one-shot callback occurs once.
    assert_eq!(note(2), 1);
    assert_eq!(edge_tick(1, 0), started + TMR_004_PERIOD);
    // The auto-reload timer is still running and the one-shot timer is stopped.
    assert_eq!(code(2), pdTRUE);
    assert_eq!(code(3), pdFALSE);
}

const TMR_005_PERIOD: TickType_t = 2;
const TMR_005_NOT_RUN: u32 = u32::MAX;

/// Callback of STD-TMR-005. It reads the priority of the task it runs on.
extern "C" fn tmr_005_callback(_expired: TimerHandle_t) {
    NOTES[0].store(oxide_rtos::uxTaskPriorityGet(ptr::null_mut()), SEQ);
    NOTES[1].fetch_add(1, SEQ);
}

extern "C" fn tmr_005_app(_arg: *mut c_void) {
    // Step 1: run the callback.
    CODES[0].store(xTimerStart(timer(0), 0), SEQ);
    vTaskDelay(TMR_005_PERIOD + 1);
    vTaskEndScheduler();
}

/// STD-TMR-005: Timer task priority
/// @relation(SRS-TMR-005)
#[test]
fn std_tmr_005_timer_task_priority() {
    let _guard = test_lock();
    clear_records();
    NOTES[0].store(TMR_005_NOT_RUN, SEQ);
    let handle = xTimerCreate(
        c"prio".as_ptr(),
        TMR_005_PERIOD,
        pdFALSE,
        ptr::null_mut(),
        Some(tmr_005_callback),
    );
    assert!(!handle.is_null());
    TIMERS[0].store(handle, SEQ);
    spawn(Some(tmr_005_app), c"app", 1);
    vTaskStartScheduler();

    assert_eq!(code(0), pdPASS);
    assert_eq!(note(1), 1);
    // Step 2: the stored priority equals configTIMER_TASK_PRIORITY.
    assert_eq!(note(0) as usize, oxide_rtos::configTIMER_TASK_PRIORITY);
}

const TMR_006_PARAMETER_2: u32 = 0xA5A5_0006;
const TMR_006_ISR_PARAMETER_2: u32 = 0x5A5A_0006;

/// Known first parameter of STD-TMR-006. Only its address is used.
static TMR_006_PARAMETER_1: AtomicU32 = AtomicU32::new(0);
/// First parameter seen by the last pended function call.
static TMR_006_SEEN_1: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
/// Task handle seen by the last pended function call.
static TMR_006_SEEN_TASK: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

fn tmr_006_parameter_1() -> *mut c_void {
    ptr::from_ref(&TMR_006_PARAMETER_1).cast_mut().cast()
}

/// Pended function of STD-TMR-006. The call count stands in for the pin of the bench.
extern "C" fn tmr_006_function(parameter_1: *mut c_void, parameter_2: u32) {
    TMR_006_SEEN_1.store(parameter_1, SEQ);
    TMR_006_SEEN_TASK.store(xTaskGetCurrentTaskHandle(), SEQ);
    NOTES[0].store(parameter_2, SEQ);
    NOTES[1].fetch_add(1, SEQ);
    if IN_ISR.load(SEQ) {
        EDGES_IN_ISR.fetch_add(1, SEQ);
    }
}

extern "C" fn tmr_006_app(_arg: *mut c_void) {
    record_task_handles();
    // Step 1: pend the function from a task.
    CODES[0].store(
        oxide_rtos::xTimerPendFunctionCall(Some(tmr_006_function), tmr_006_parameter_1(), TMR_006_PARAMETER_2, 0),
        SEQ,
    );
    vTaskDelay(1);
    // Step 2: store the record for the comparison.
    NOTES[2].store(NOTES[1].load(SEQ), SEQ);
    NOTES[3].store(NOTES[0].load(SEQ), SEQ);
    HANDLES[2].store(TMR_006_SEEN_TASK.load(SEQ), SEQ);
    HANDLES[3].store(TMR_006_SEEN_1.load(SEQ), SEQ);
    TMR_006_SEEN_1.store(ptr::null_mut(), SEQ);
    TMR_006_SEEN_TASK.store(ptr::null_mut(), SEQ);

    // Interrupt Context is an applicable state: pend from an interrupt. The command queue has
    // room for its length only while the interrupt is active, and the call does not block.
    let mut woken: BaseType_t = pdFALSE;
    let mut passed = 0;
    vPortSimulateInterruptEnter();
    IN_ISR.store(true, SEQ);
    for _ in 0..oxide_rtos::config::configTIMER_QUEUE_LENGTH {
        let sent = oxide_rtos::xTimerPendFunctionCallFromISR(
            Some(tmr_006_function),
            tmr_006_parameter_1(),
            TMR_006_ISR_PARAMETER_2,
            &mut woken,
        );
        if sent == pdPASS {
            passed += 1;
        }
    }
    CODES[1].store(
        oxide_rtos::xTimerPendFunctionCallFromISR(
            Some(tmr_006_function),
            tmr_006_parameter_1(),
            TMR_006_ISR_PARAMETER_2,
            &mut woken,
        ),
        SEQ,
    );
    CODES[2].store(woken, SEQ);
    NOTES[4].store(passed, SEQ);
    NOTES[5].store(NOTES[1].load(SEQ), SEQ);
    IN_ISR.store(false, SEQ);
    vPortSimulateInterruptExit();
    vTaskDelay(1);
    vTaskEndScheduler();
}

/// STD-TMR-006: Pended function
/// @relation(SRS-TMR-006)
#[test]
fn std_tmr_006_pended_function() {
    let _guard = test_lock();
    clear_records();
    TMR_006_SEEN_1.store(ptr::null_mut(), SEQ);
    TMR_006_SEEN_TASK.store(ptr::null_mut(), SEQ);
    spawn(Some(tmr_006_app), c"app", 1);
    vTaskStartScheduler();

    let commander = HANDLES[H_COMMANDER].load(SEQ);
    let timer_task = HANDLES[H_TIMER_TASK].load(SEQ);
    assert!(!commander.is_null());
    assert!(!timer_task.is_null());
    assert_ne!(commander, timer_task);

    // The function pended from a task ran once, on the timer task and not on the caller,
    // with the parameters passed in.
    assert_eq!(code(0), pdPASS);
    assert_eq!(note(2), 1);
    assert_ne!(HANDLES[2].load(SEQ), commander);
    assert_eq!(HANDLES[2].load(SEQ), timer_task);
    assert_eq!(HANDLES[3].load(SEQ), tmr_006_parameter_1());
    assert_eq!(note(3), TMR_006_PARAMETER_2);

    // From an interrupt: the calls passed while the command queue had room and the next call
    // failed without blocking. No function ran before the interrupt returned.
    let length = oxide_rtos::config::configTIMER_QUEUE_LENGTH as u32;
    assert_eq!(note(4), length);
    assert_eq!(code(1), oxide_rtos::pdFAIL);
    assert_eq!(code(2), pdTRUE);
    assert_eq!(note(5), 1);
    assert_eq!(EDGES_IN_ISR.load(SEQ), 0);
    // Every queued function then ran on the timer task with the parameters passed in.
    assert_eq!(note(1), 1 + length);
    assert_eq!(TMR_006_SEEN_TASK.load(SEQ), timer_task);
    assert_eq!(TMR_006_SEEN_1.load(SEQ), tmr_006_parameter_1());
    assert_eq!(note(0), TMR_006_ISR_PARAMETER_2);
}
