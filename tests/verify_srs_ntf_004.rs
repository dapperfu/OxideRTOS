//! Host verification of ulTaskNotifyTake and its indexed form, written from the requirement text and STD-NTF-004.
//!
//! @relation(SRS-NTF-004)

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    configTASK_NOTIFICATION_ARRAY_ENTRIES, eNotifyAction, pdFALSE, pdPASS, pdTRUE, portMAX_DELAY, test_lock,
    ulTaskGenericNotifyTake, ulTaskNotifyTake, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate,
    xTaskGenericNotify, xTaskGetCurrentTaskHandle, xTaskGetTickCount, xTaskNotifyGive, TaskHandle_t,
};

const LAST: u32 = (configTASK_NOTIFICATION_ARRAY_ENTRIES - 1) as u32;

static WAITER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static R: [AtomicU32; 12] = [const { AtomicU32::new(u32::MAX) }; 12];
static GIVER_RAN: AtomicBool = AtomicBool::new(false);
static BLOCKED: AtomicBool = AtomicBool::new(false);

fn store(me: TaskHandle_t, index: u32, value: u32) {
    let _ = xTaskGenericNotify(
        me,
        index,
        value,
        eNotifyAction::eSetValueWithOverwrite,
        core::ptr::null_mut(),
    );
}

extern "C" fn waiter(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    // Clear true returns the value and leaves zero.
    store(me, 0, 3);
    R[0].store(ulTaskNotifyTake(pdTRUE, 0), Ordering::SeqCst);
    R[1].store(ulTaskNotifyTake(pdFALSE, 0), Ordering::SeqCst);
    // Clear false returns the value and decrements it.
    store(me, 0, 3);
    R[2].store(ulTaskNotifyTake(pdFALSE, 0), Ordering::SeqCst);
    R[3].store(ulTaskNotifyTake(pdFALSE, 0), Ordering::SeqCst);
    // Timeout of 4 from zero returns zero after 4 ticks.
    store(me, 0, 0);
    let start = xTaskGetTickCount();
    R[4].store(ulTaskNotifyTake(pdTRUE, 4), Ordering::SeqCst);
    R[5].store(xTaskGetTickCount().wrapping_sub(start), Ordering::SeqCst);
    // Indexed form on index N-1.
    store(me, LAST, 5);
    R[6].store(ulTaskGenericNotifyTake(LAST, pdFALSE, 0), Ordering::SeqCst);
    R[7].store(ulTaskGenericNotifyTake(LAST, pdTRUE, 0), Ordering::SeqCst);
    store(me, LAST, 0);
    let start = xTaskGetTickCount();
    R[8].store(ulTaskGenericNotifyTake(LAST, pdFALSE, 2), Ordering::SeqCst);
    R[9].store(xTaskGetTickCount().wrapping_sub(start), Ordering::SeqCst);
    // A take from zero waits until another task gives.
    store(me, 0, 0);
    BLOCKED.store(true, Ordering::SeqCst);
    R[10].store(ulTaskNotifyTake(pdTRUE, portMAX_DELAY), Ordering::SeqCst);
    R[11].store(u32::from(GIVER_RAN.load(Ordering::SeqCst)), Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn giver(_arg: *mut c_void) {
    loop {
        if BLOCKED.load(Ordering::SeqCst) {
            GIVER_RAN.store(true, Ordering::SeqCst);
            let _ = xTaskNotifyGive(WAITER.load(Ordering::SeqCst) as TaskHandle_t);
        }
        vTaskDelay(1);
    }
}

#[test]
fn take_clears_or_decrements_and_times_out() {
    let _guard = test_lock();
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    let code = xTaskCreate(Some(waiter), c"w".as_ptr(), 2048, core::ptr::null_mut(), 2, &mut handle);
    assert_eq!(code, pdPASS);
    WAITER.store(handle, Ordering::SeqCst);
    let code = xTaskCreate(
        Some(giver),
        c"g".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    let r: Vec<u32> = R.iter().map(|v| v.load(Ordering::SeqCst)).collect();
    assert_eq!(r[0], 3, "clear true returns the value");
    assert_eq!(r[1], 0, "clear true leaves zero");
    assert_eq!(r[2], 3, "clear false returns the value");
    assert_eq!(r[3], 2, "clear false decrements the value");
    assert_eq!(r[4], 0, "the timeout returns zero");
    assert_eq!(r[5], 4, "the timeout lasts 4 ticks");
    assert_eq!(r[6], 5, "indexed clear false returns the value");
    assert_eq!(
        r[7], 4,
        "indexed clear false decremented the value; clear true returns it"
    );
    assert_eq!(r[8], 0, "indexed timeout returns zero");
    assert_eq!(r[9], 2, "indexed timeout lasts 2 ticks");
    assert_eq!(r[10], 1, "a give wakes the take with the value 1");
    assert_eq!(r[11], 1, "the take waited for the give");
}

/// Run the C compiler on `body` after the FreeRTOS.h and task.h includes, with the given mode flag.
fn c_compile(tag: &str, mode: &str, body: &str) -> String {
    let include = concat!(env!("CARGO_MANIFEST_DIR"), "/include");
    let dir = std::env::temp_dir().join(format!("oxide-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("names.c");
    std::fs::write(&src, format!("#include \"FreeRTOS.h\"\n#include \"task.h\"\n{body}\n")).unwrap();
    let out = std::process::Command::new("cc")
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror", mode, "-I", include])
        .arg(&src)
        .output()
        .expect("a C compiler named cc is needed for this check");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

/// The text of the preprocessed line that starts with `label:`, without spaces or parentheses.
fn expanded(text: &str, label: &str) -> String {
    let line = text.lines().find(|l| l.starts_with(label)).expect("labelled line");
    line[label.len()..]
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '(' && *c != ')')
        .collect()
}

/// Check that each reference name expands to the same call as its reference Generic form.
fn check_expansions(tag: &str, pairs: &[(&str, &str)]) {
    let mut body = String::new();
    for (i, (name_call, generic_call)) in pairs.iter().enumerate() {
        body.push_str(&format!("A{i}: {name_call};\nB{i}: {generic_call};\n"));
    }
    let text = c_compile(tag, "-E", &body);
    for (i, (name_call, generic_call)) in pairs.iter().enumerate() {
        assert_eq!(
            expanded(&text, &format!("A{i}:")),
            expanded(&text, &format!("B{i}:")),
            "{name_call} is {generic_call}"
        );
    }
}

/// The reference names compile as C calls and expand to the Generic services this file drives.
#[test]
fn take_names_are_callable_from_c() {
    check_expansions(
        "ntf004",
        &[(
            "ulTaskNotifyTakeIndexed(0u, pdTRUE, 4u)",
            "ulTaskGenericNotifyTake(0u, pdTRUE, 4u)",
        )],
    );
    let body = r#"uint32_t use_names(void) {
    uint32_t v = ulTaskNotifyTake(pdTRUE, 4u);
    v += ulTaskNotifyTakeIndexed(0u, pdFALSE, 4u);
    return v;
}"#;
    let _ = c_compile("ntf004", "-fsyntax-only", body);
}
