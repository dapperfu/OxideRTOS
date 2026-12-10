//! Host checks written from the text of IRS-API-004, for the task.h names.
//!
//! A C file uses each added task.h name. It is compiled with the host C
//! compiler, and every symbol it needs must be one this kernel exports.
//!
//! @relation(IRS-API-004)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use oxide_rtos::{
    pdFALSE, pdPASS, pdTRUE, portMAX_DELAY, test_lock, ulTaskGenericNotifyTake, uxTaskBasePriorityGet,
    uxTaskPriorityGet, vPortClearInterruptMaskFromISR, vPortSimulateInterruptEnter, vPortSimulateInterruptExit,
    vTaskDelay, vTaskEndScheduler, vTaskGenericNotifyGiveFromISR, vTaskSetTimeOutState, vTaskStartScheduler,
    xPortSetInterruptMaskFromISR, xPortSysTickHandler, xSemaphoreCreateMutex, xSemaphoreGive, xSemaphoreTake,
    xTaskCatchUpTicks, xTaskCheckForTimeOut, xTaskCreate, xTaskCreateStatic, xTaskGetCurrentTaskHandle,
    xTaskGetCurrentTaskHandleForCore, xTaskGetIdleTaskHandle, xTaskGetIdleTaskHandleForCore, xTaskGetStaticBuffers,
    xTaskGetTickCount, xTaskPeriodicDelay, StackType_t, StaticTask_t, TaskHandle_t, TimeOut_t, TICK_HITS,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

const SOURCE: &str = r#"
#include "FreeRTOS.h"
#include "task.h"
TaskStatus_t status;
TaskParameters_t parameters;
TimeOut_t timeout;
MemoryRegion_t region;
eSleepModeStatus sleep_status = eStandardSleep;
const char *version = tskKERNEL_VERSION_NUMBER;
int numbers[] = { tskKERNEL_VERSION_MAJOR, tskKERNEL_VERSION_MINOR, tskKERNEL_VERSION_BUILD };
void use_task_names(TaskHandle_t t, uint32_t *v, BaseType_t *w, TickType_t *last) {
    ConstTaskHandle_t c = t;
    (void)c;
    UBaseType_t p = tskIDLE_PRIORITY + (tskNO_AFFINITY == (UBaseType_t)-1);
    (void)p;
    (void)xTaskNotify(t, 1, eSetBits);
    (void)xTaskNotifyIndexed(t, 0, 1, eSetBits);
    (void)xTaskNotifyAndQuery(t, 1, eSetBits, v);
    (void)xTaskNotifyAndQueryIndexed(t, 0, 1, eSetBits, v);
    (void)xTaskNotifyFromISR(t, 1, eSetBits, w);
    (void)xTaskNotifyIndexedFromISR(t, 0, 1, eSetBits, w);
    (void)xTaskNotifyAndQueryFromISR(t, 1, eSetBits, v, w);
    (void)xTaskNotifyAndQueryIndexedFromISR(t, 0, 1, eSetBits, v, w);
    (void)xTaskNotifyWaitIndexed(0, 0, 0, v, 0);
    (void)xTaskNotifyGiveIndexed(t, tskDEFAULT_INDEX_TO_NOTIFY);
    vTaskNotifyGiveIndexedFromISR(t, 0, w);
    (void)ulTaskNotifyTakeIndexed(0, pdTRUE, 0);
    (void)xTaskNotifyStateClearIndexed(t, 0);
    (void)ulTaskNotifyValueClearIndexed(t, 0, 1);
    vTaskDelayUntil(last, 1);
    (void)taskVALID_CORE_ID(0);
    taskYIELD_WITHIN_API();
    UBaseType_t saved = taskENTER_CRITICAL_FROM_ISR();
    taskEXIT_CRITICAL_FROM_ISR(saved);
    (void)xTaskPeriodicDelay(last, 1);
    vTaskSetTimeOutState(&timeout);
    (void)xTaskCheckForTimeOut(&timeout, last);
    (void)xTaskCatchUpTicks(1);
    StackType_t *stack;
    StaticTask_t *buffer;
    (void)xTaskGetStaticBuffers(t, &stack, &buffer);
    (void)uxTaskBasePriorityGet(t);
    (void)uxTaskBasePriorityGetFromISR(t);
    (void)xTaskGetCurrentTaskHandleForCore(0);
    (void)xTaskGetIdleTaskHandleForCore(0);
}
"#;

fn exports(root: &Path) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut stack = vec![root.join("src")];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                let mut lines = text.lines();
                while let Some(line) = lines.next() {
                    if line.trim() == "#[no_mangle]" {
                        let next = lines.next().unwrap_or("");
                        if let Some(rest) = next.split("fn ").nth(1) {
                            names.insert(rest.split('(').next().unwrap().trim().to_string());
                        }
                    }
                }
            }
        }
    }
    names
}

fn undefined_symbols(root: &Path, name: &str, source: &str) -> BTreeSet<String> {
    let dir: PathBuf = root.join("target").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("use.c");
    let object = dir.join("use.o");
    std::fs::write(&file, source).unwrap();
    let out = Command::new("cc")
        .args([
            "-std=c99",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-Wno-unused-parameter",
            "-fno-stack-protector",
            "-c",
        ])
        .arg("-I")
        .arg(root.join("include"))
        .arg(&file)
        .arg("-o")
        .arg(&object)
        .output()
        .expect("a host C compiler named cc is required");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let out = Command::new("nm")
        .arg("-u")
        .arg(&object)
        .output()
        .expect("nm is required");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.split_whitespace().last().map(str::to_string))
        .collect()
}

#[test]
fn every_task_h_name_compiles_and_resolves_to_an_exported_symbol() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let exported = exports(&root);
    let needed = undefined_symbols(&root, "impl_irs_api_004_task", SOURCE);
    assert!(!needed.is_empty());
    let missing: Vec<_> = needed.difference(&exported).collect();
    assert!(missing.is_empty(), "not exported: {missing:?}");
}

static TAKEN: AtomicU32 = AtomicU32::new(0);

extern "C" fn taker(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    vPortSimulateInterruptEnter();
    let mut woken = 0;
    vTaskGenericNotifyGiveFromISR(me, 0, &mut woken);
    vTaskGenericNotifyGiveFromISR(me, 0, &mut woken);
    vPortSimulateInterruptExit();
    TAKEN.store(ulTaskGenericNotifyTake(0, 1, 0), Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn the_indexed_give_from_isr_increments_the_entry() {
    let _guard = test_lock();
    assert_eq!(
        xTaskCreate(
            Some(taker),
            c"t".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(TAKEN.load(Ordering::SeqCst), 2);
}

static TICKS_MASKED: AtomicU32 = AtomicU32::new(u32::MAX);
static TICKS_AFTER: AtomicU32 = AtomicU32::new(u32::MAX);

extern "C" fn masker(_arg: *mut c_void) {
    let start = xTaskGetTickCount();
    let saved = xPortSetInterruptMaskFromISR();
    xPortSysTickHandler();
    TICKS_MASKED.store(xTaskGetTickCount() - start, Ordering::SeqCst);
    vPortClearInterruptMaskFromISR(saved);
    TICKS_AFTER.store(xTaskGetTickCount() - start, Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn the_isr_mask_holds_a_tick_until_it_is_restored() {
    let _guard = test_lock();
    assert_eq!(
        xTaskCreate(
            Some(masker),
            c"m".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(TICKS_MASKED.load(Ordering::SeqCst), 0);
    assert_eq!(TICKS_AFTER.load(Ordering::SeqCst), 1);
}

static PERIODS: [AtomicU32; 6] = [const { AtomicU32::new(u32::MAX) }; 6];

extern "C" fn periodic(_arg: *mut c_void) {
    let mut last: u32 = 0;
    PERIODS[0].store(xTaskPeriodicDelay(&mut last, 5), Ordering::SeqCst);
    PERIODS[1].store(xTaskGetTickCount(), Ordering::SeqCst);
    PERIODS[2].store(xTaskPeriodicDelay(&mut last, 5), Ordering::SeqCst);
    PERIODS[3].store(xTaskGetTickCount(), Ordering::SeqCst);
    // Running 12 ticks late, three periods have passed and the next wake keeps the phase.
    vTaskDelay(12);
    PERIODS[4].store(xTaskPeriodicDelay(&mut last, 5), Ordering::SeqCst);
    PERIODS[5].store(xTaskGetTickCount() * 100 + last, Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn the_periodic_delay_keeps_its_phase_and_counts_the_periods() {
    let _guard = test_lock();
    assert_eq!(
        xTaskCreate(
            Some(periodic),
            c"p".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    let got: Vec<u32> = PERIODS.iter().map(|v| v.load(Ordering::SeqCst)).collect();
    assert_eq!(got, vec![0, 5, 1, 10, 3, 25 * 100 + 20]);
}

static TIMEOUT: [AtomicU32; 6] = [const { AtomicU32::new(u32::MAX) }; 6];

extern "C" fn waiter(_arg: *mut c_void) {
    let mut timeout = TimeOut_t::default();
    vTaskSetTimeOutState(&mut timeout);
    let mut ticks = 5;
    vTaskDelay(2);
    TIMEOUT[0].store(xTaskCheckForTimeOut(&mut timeout, &mut ticks) as u32, Ordering::SeqCst);
    TIMEOUT[1].store(ticks, Ordering::SeqCst);
    vTaskDelay(3);
    TIMEOUT[2].store(xTaskCheckForTimeOut(&mut timeout, &mut ticks) as u32, Ordering::SeqCst);
    TIMEOUT[3].store(ticks, Ordering::SeqCst);
    let mut forever = portMAX_DELAY;
    vTaskDelay(4);
    TIMEOUT[4].store(
        xTaskCheckForTimeOut(&mut timeout, &mut forever) as u32,
        Ordering::SeqCst,
    );
    TIMEOUT[5].store(forever, Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn a_time_out_counts_down_the_ticks_left_and_ends_when_they_run_out() {
    let _guard = test_lock();
    assert_eq!(
        xTaskCreate(
            Some(waiter),
            c"w".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    let got: Vec<u32> = TIMEOUT.iter().map(|v| v.load(Ordering::SeqCst)).collect();
    assert_eq!(
        got,
        vec![pdFALSE as u32, 3, pdTRUE as u32, 0, pdFALSE as u32, portMAX_DELAY]
    );
}

static CAUGHT: [AtomicU32; 2] = [const { AtomicU32::new(u32::MAX) }; 2];

extern "C" fn catcher(_arg: *mut c_void) {
    let tick = xTaskGetTickCount();
    let hits = TICK_HITS.load(Ordering::SeqCst);
    xTaskCatchUpTicks(4);
    CAUGHT[0].store(xTaskGetTickCount() - tick, Ordering::SeqCst);
    CAUGHT[1].store(TICK_HITS.load(Ordering::SeqCst) - hits, Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn catching_up_applies_the_ticks_without_the_tick_hook() {
    let _guard = test_lock();
    assert_eq!(
        xTaskCreate(
            Some(catcher),
            c"c".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(CAUGHT[0].load(Ordering::SeqCst), 4);
    assert_eq!(CAUGHT[1].load(Ordering::SeqCst), 0);
}

#[test]
fn static_buffers_are_returned_only_for_a_static_task() {
    let _guard = test_lock();
    let mut tcb: StaticTask_t = unsafe { core::mem::zeroed() };
    let mut stack = [0 as StackType_t; 512];
    let task = xTaskCreateStatic(
        Some(taker),
        c"s".as_ptr(),
        512,
        core::ptr::null_mut(),
        1,
        stack.as_mut_ptr(),
        &mut tcb,
    );
    assert!(!task.is_null());
    let mut got_stack: *mut StackType_t = core::ptr::null_mut();
    let mut got_tcb: *mut StaticTask_t = core::ptr::null_mut();
    assert_eq!(xTaskGetStaticBuffers(task, &mut got_stack, &mut got_tcb), pdTRUE);
    assert_eq!(got_stack, stack.as_mut_ptr());
    assert_eq!(got_tcb, &mut tcb as *mut StaticTask_t);
    let mut heap_task: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(
            Some(taker),
            c"h".as_ptr(),
            512,
            core::ptr::null_mut(),
            1,
            &mut heap_task
        ),
        pdPASS
    );
    assert_eq!(xTaskGetStaticBuffers(heap_task, &mut got_stack, &mut got_tcb), pdFALSE);
}

static MUTEX: AtomicUsize = AtomicUsize::new(0);
static LOW: AtomicUsize = AtomicUsize::new(0);
static PRIOS: [AtomicU32; 4] = [const { AtomicU32::new(u32::MAX) }; 4];

extern "C" fn holder(_arg: *mut c_void) {
    let mutex = MUTEX.load(Ordering::SeqCst) as _;
    xSemaphoreTake(mutex, 0);
    // The high task blocks on the mutex at tick 1, so this task inherits its priority.
    vTaskDelay(2);
    let me = LOW.load(Ordering::SeqCst) as TaskHandle_t;
    PRIOS[0].store(uxTaskPriorityGet(me), Ordering::SeqCst);
    PRIOS[1].store(uxTaskBasePriorityGet(me), Ordering::SeqCst);
    PRIOS[2].store((xTaskGetCurrentTaskHandleForCore(0) == me) as u32, Ordering::SeqCst);
    PRIOS[3].store(
        (xTaskGetIdleTaskHandleForCore(0) == xTaskGetIdleTaskHandle() && xTaskGetCurrentTaskHandleForCore(1).is_null())
            as u32,
        Ordering::SeqCst,
    );
    xSemaphoreGive(mutex);
    vTaskEndScheduler();
}

extern "C" fn blocker(_arg: *mut c_void) {
    vTaskDelay(1);
    xSemaphoreTake(MUTEX.load(Ordering::SeqCst) as _, portMAX_DELAY);
    vTaskDelay(portMAX_DELAY);
}

#[test]
fn the_base_priority_ignores_inheritance_and_the_core_queries_name_core_0() {
    let _guard = test_lock();
    let mutex = xSemaphoreCreateMutex();
    MUTEX.store(mutex as usize, Ordering::SeqCst);
    let mut low: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(Some(holder), c"l".as_ptr(), 2048, core::ptr::null_mut(), 1, &mut low),
        pdPASS
    );
    LOW.store(low as usize, Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(blocker),
            c"b".as_ptr(),
            2048,
            core::ptr::null_mut(),
            3,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    let got: Vec<u32> = PRIOS.iter().map(|v| v.load(Ordering::SeqCst)).collect();
    assert_eq!(got, vec![3, 1, 1, 1]);
}
