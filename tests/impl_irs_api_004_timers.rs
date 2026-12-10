//! Host checks written from the text of IRS-API-004, for the timers.h names.
//!
//! A C file uses each added name. It is compiled with the host C compiler, and
//! every symbol it needs must be one this kernel exports. The added services
//! are then checked against the reference behavior.
//!
//! @relation(IRS-API-004)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{
    pcTimerGetName, pdFALSE, pdPASS, pdTRUE, pvTimerGetTimerID, test_lock, tmrCOMMAND_START, tmrCOMMAND_START_FROM_ISR,
    uxTimerGetReloadMode, vPortSimulateInterruptEnter, vPortSimulateInterruptExit, vTaskDelay, vTaskEndScheduler,
    vTaskStartScheduler, vTimerSetReloadMode, vTimerSetTimerID, xTaskCreate, xTaskGetTickCount, xTimerCreate,
    xTimerCreateStatic, xTimerGenericCommandFromISR, xTimerGenericCommandFromTask, xTimerGetExpiryTime,
    xTimerGetPeriod, xTimerGetReloadMode, xTimerGetStaticBuffer, xTimerGetTimerDaemonTaskHandle,
    xTimerPendFunctionCallFromISR, StaticTimer_t, TimerHandle_t,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

const SOURCE: &str = r#"
#include "FreeRTOS.h"
#include "timers.h"
StaticTimer_t timer_buffer;
BaseType_t commands[] = { tmrCOMMAND_EXECUTE_CALLBACK_FROM_ISR, tmrCOMMAND_START_DONT_TRACE, tmrFIRST_FROM_ISR_COMMAND };
static void later(void *p, uint32_t v) { (void)p; (void)v; }
void use_timer_names(TimerHandle_t t, BaseType_t *w) {
    StaticTimer_t *buffer;
    (void)xTimerGenericCommandFromTask(t, tmrCOMMAND_START, 0, NULL, 0);
    (void)xTimerGenericCommandFromISR(t, tmrCOMMAND_STOP_FROM_ISR, 0, w, 0);
    (void)xTimerPendFunctionCallFromISR(later, NULL, 0, w);
    (void)pcTimerGetName(t);
    vTimerSetTimerID(t, pvTimerGetTimerID(t));
    (void)xTimerGetPeriod(t);
    (void)xTimerGetExpiryTime(t);
    vTimerSetReloadMode(t, xTimerGetReloadMode(t));
    (void)uxTimerGetReloadMode(t);
    (void)xTimerGetStaticBuffer(t, &buffer);
    (void)xTimerGetTimerDaemonTaskHandle();
    (void)xTimerStartFromISR(t, w);
    (void)xTimerStopFromISR(t, w);
    (void)xTimerChangePeriodFromISR(t, 5, w);
    (void)xTimerResetFromISR(t, w);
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
fn every_timers_name_compiles_and_resolves_to_an_exported_symbol() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let exported = exports(&root);
    let needed = undefined_symbols(&root, "impl_irs_api_004_timers", SOURCE);
    assert!(!needed.is_empty());
    let missing: Vec<_> = needed.difference(&exported).collect();
    assert!(missing.is_empty(), "not exported: {missing:?}");
}

extern "C" fn tick_cb(_timer: TimerHandle_t) {
    FIRED.fetch_add(1, Ordering::SeqCst);
}

#[test]
fn the_timer_queries_and_setters_follow_the_reference() {
    let _guard = test_lock();
    let timer = xTimerCreate(c"blink".as_ptr(), 10, 0, 3 as *mut c_void, Some(tick_cb));
    let name = unsafe { core::ffi::CStr::from_ptr(pcTimerGetName(timer)) };
    assert_eq!(name.to_bytes(), b"blink");
    assert_eq!(pvTimerGetTimerID(timer) as usize, 3);
    vTimerSetTimerID(timer, 4 as *mut c_void);
    assert_eq!(pvTimerGetTimerID(timer) as usize, 4);
    assert_eq!(xTimerGetPeriod(timer), 10);
    assert_eq!(xTimerGetReloadMode(timer), pdFALSE);
    vTimerSetReloadMode(timer, pdTRUE);
    assert_eq!(xTimerGetReloadMode(timer), pdTRUE);
    assert_eq!(uxTimerGetReloadMode(timer), 1);
    let mut buffer: *mut StaticTimer_t = core::ptr::null_mut();
    assert_eq!(xTimerGetStaticBuffer(timer, &mut buffer), pdFALSE);
    let mut storage = StaticTimer_t { bytes: [0; 256] };
    let fixed = xTimerCreateStatic(c"s".as_ptr(), 5, 0, core::ptr::null_mut(), Some(tick_cb), &mut storage);
    assert_eq!(xTimerGetStaticBuffer(fixed, &mut buffer), pdTRUE);
    assert_eq!(buffer, &mut storage as *mut StaticTimer_t);
}

static FIRED: AtomicU32 = AtomicU32::new(0);
static PENDED: AtomicU32 = AtomicU32::new(0);
static SEEN: [AtomicU32; 5] = [const { AtomicU32::new(u32::MAX) }; 5];
static TIMER: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

extern "C" fn pended(_arg: *mut c_void, value: u32) {
    PENDED.store(value, Ordering::SeqCst);
}

extern "C" fn driver(_arg: *mut c_void) {
    let timer = TIMER.load(Ordering::SeqCst) as TimerHandle_t;
    SEEN[0].store(u32::from(!xTimerGetTimerDaemonTaskHandle().is_null()), Ordering::SeqCst);
    let start = xTaskGetTickCount();
    SEEN[1].store(
        xTimerGenericCommandFromTask(timer, tmrCOMMAND_START, start, core::ptr::null_mut(), 5) as u32,
        Ordering::SeqCst,
    );
    vTaskDelay(1);
    SEEN[2].store(xTimerGetExpiryTime(timer).wrapping_sub(start), Ordering::SeqCst);
    vTaskDelay(5);
    vPortSimulateInterruptEnter();
    let mut woken = pdFALSE;
    let now = xTaskGetTickCount();
    let a = xTimerGenericCommandFromISR(timer, tmrCOMMAND_START_FROM_ISR, now, &mut woken, 0);
    let b = xTimerPendFunctionCallFromISR(Some(pended), core::ptr::null_mut(), 77, &mut woken);
    vPortSimulateInterruptExit();
    SEEN[3].store((a == pdPASS && b == pdPASS) as u32, Ordering::SeqCst);
    vTaskDelay(6);
    SEEN[4].store(PENDED.load(Ordering::SeqCst), Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn task_and_interrupt_commands_reach_the_timer_service() {
    let _guard = test_lock();
    FIRED.store(0, Ordering::SeqCst);
    let timer = xTimerCreate(c"t".as_ptr(), 3, 0, core::ptr::null_mut(), Some(tick_cb));
    TIMER.store(timer as usize, Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(driver),
            c"d".as_ptr(),
            4096,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    let got: Vec<u32> = SEEN.iter().map(|v| v.load(Ordering::SeqCst)).collect();
    assert_eq!(got, vec![1, pdPASS as u32, 3, 1, 77]);
    assert_eq!(FIRED.load(Ordering::SeqCst), 2);
}
