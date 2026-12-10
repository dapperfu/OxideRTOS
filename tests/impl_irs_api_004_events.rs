//! Host checks written from the text of IRS-API-004, for the event_groups.h names.
//!
//! A C file uses each added name. It is compiled with the host C compiler, and
//! every symbol it needs must be one this kernel exports. The added services
//! are then checked against the reference behavior.
//!
//! @relation(IRS-API-004)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use oxide_rtos::{
    pdFALSE, pdPASS, pdTRUE, test_lock, vEventGroupClearBitsCallback, vEventGroupSetBitsCallback,
    vPortSimulateInterruptEnter, vPortSimulateInterruptExit, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler,
    xEventGroupClearBits, xEventGroupClearBitsFromISR, xEventGroupCreate, xEventGroupCreateStatic,
    xEventGroupGetBitsFromISR, xEventGroupGetStaticBuffer, xEventGroupSetBits, xTaskCreate, EventGroupHandle_t,
    StaticEventGroup_t,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

const SOURCE: &str = r#"
#include "FreeRTOS.h"
#include "event_groups.h"
uint32_t control[] = { eventCLEAR_EVENTS_ON_EXIT_BIT, eventUNBLOCKED_DUE_TO_BIT_SET, eventWAIT_FOR_ALL_BITS,
                       eventEVENT_BITS_CONTROL_BYTES };
void use_event_names(EventGroupHandle_t g) {
    StaticEventGroup_t *buffer;
    (void)xEventGroupClearBitsFromISR(g, 1);
    (void)xEventGroupGetBitsFromISR(g);
    (void)xEventGroupGetStaticBuffer(g, &buffer);
    vEventGroupSetBitsCallback(g, 1);
    vEventGroupClearBitsCallback(g, 1);
    (void)xEventGroupGetBits(g);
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
fn every_event_groups_name_compiles_and_resolves_to_an_exported_symbol() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let exported = exports(&root);
    let needed = undefined_symbols(&root, "impl_irs_api_004_events", SOURCE);
    assert!(!needed.is_empty());
    let missing: Vec<_> = needed.difference(&exported).collect();
    assert!(missing.is_empty(), "not exported: {missing:?}");
}

#[test]
fn the_callbacks_queries_and_static_buffer_follow_the_reference() {
    let _guard = test_lock();
    let group = xEventGroupCreate();
    vEventGroupSetBitsCallback(group.cast(), 0x6);
    assert_eq!(xEventGroupGetBitsFromISR(group), 0x6);
    vEventGroupClearBitsCallback(group.cast(), 0x2);
    assert_eq!(xEventGroupClearBits(group, 0), 0x4);
    let mut buffer: *mut StaticEventGroup_t = core::ptr::null_mut();
    assert_eq!(xEventGroupGetStaticBuffer(group, &mut buffer), pdFALSE);
    let mut storage = StaticEventGroup_t { bytes: [0; 256] };
    let fixed = xEventGroupCreateStatic(&mut storage);
    assert_eq!(xEventGroupGetStaticBuffer(fixed, &mut buffer), pdTRUE);
    assert_eq!(buffer, &mut storage as *mut StaticEventGroup_t);
}

static GROUP: AtomicUsize = AtomicUsize::new(0);
static SEEN: [AtomicU32; 3] = [const { AtomicU32::new(u32::MAX) }; 3];

extern "C" fn clearer(_arg: *mut c_void) {
    let group = GROUP.load(Ordering::SeqCst) as EventGroupHandle_t;
    xEventGroupSetBits(group, 0x3);
    vPortSimulateInterruptEnter();
    let code = xEventGroupClearBitsFromISR(group, 0x1);
    // The clear is queued to the timer service task, so the bits are unchanged in the interrupt.
    let in_isr = xEventGroupGetBitsFromISR(group);
    vPortSimulateInterruptExit();
    vTaskDelay(1);
    SEEN[0].store(code as u32, Ordering::SeqCst);
    SEEN[1].store(in_isr, Ordering::SeqCst);
    SEEN[2].store(xEventGroupClearBits(group, 0), Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn a_clear_from_an_interrupt_runs_in_the_timer_service_task() {
    let _guard = test_lock();
    GROUP.store(xEventGroupCreate() as usize, Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(clearer),
            c"c".as_ptr(),
            4096,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    let got: Vec<u32> = SEEN.iter().map(|v| v.load(Ordering::SeqCst)).collect();
    assert_eq!(got, vec![pdPASS as u32, 0x3, 0x2]);
}
