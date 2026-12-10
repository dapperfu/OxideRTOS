//! Host checks written from the text of IRS-API-004, for the task.h names.
//!
//! A C file uses each added task.h name. It is compiled with the host C
//! compiler, and every symbol it needs must be one this kernel exports.
//!
//! @relation(IRS-API-004)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, test_lock, vPortClearInterruptMaskFromISR, vPortSimulateInterruptEnter, vPortSimulateInterruptExit,
    vTaskEndScheduler, vTaskGenericNotifyGiveFromISR, vTaskStartScheduler, xPortSetInterruptMaskFromISR,
    xPortSysTickHandler, xTaskCreate, xTaskGetCurrentTaskHandle, xTaskGetTickCount, ulTaskGenericNotifyTake,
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
        .args(["-std=c99", "-Wall", "-Wextra", "-Werror", "-Wno-unused-parameter", "-c"])
        .arg("-I")
        .arg(root.join("include"))
        .arg(&file)
        .arg("-o")
        .arg(&object)
        .output()
        .expect("a host C compiler named cc is required");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let out = Command::new("nm").arg("-u").arg(&object).output().expect("nm is required");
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
    assert_eq!(xTaskCreate(Some(taker), c"t".as_ptr(), 2048, core::ptr::null_mut(), 1, core::ptr::null_mut()), pdPASS);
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
    assert_eq!(xTaskCreate(Some(masker), c"m".as_ptr(), 2048, core::ptr::null_mut(), 1, core::ptr::null_mut()), pdPASS);
    vTaskStartScheduler();
    assert_eq!(TICKS_MASKED.load(Ordering::SeqCst), 0);
    assert_eq!(TICKS_AFTER.load(Ordering::SeqCst), 1);
}
