//! Host verification of the five notify actions, written from the requirement text and the STD-NTF-002 cases.
//!
//! The reference defines xTaskNotify as xTaskGenericNotify on index 0 and xTaskNotifyIndexed as xTaskGenericNotify on
//! the given index, so both forms are driven through xTaskGenericNotify here.
//!
//! @relation(SRS-NTF-002)

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    configTASK_NOTIFICATION_ARRAY_ENTRIES, eNotifyAction, pdFAIL, pdPASS, pdTRUE, portMAX_DELAY, test_lock, vTaskDelay,
    vTaskEndScheduler, vTaskStartScheduler, xTaskCreate, xTaskGenericNotify, xTaskGenericNotifyWait,
    xTaskGetCurrentTaskHandle, TaskHandle_t,
};

const LAST: u32 = (configTASK_NOTIFICATION_ARRAY_ENTRIES - 1) as u32;

/// One row: start value, action, notified value, whether a notification is pending first, expected return,
/// expected value after the call.
const ROWS: [(u32, eNotifyAction, u32, bool, i32, u32); 10] = [
    (5, eNotifyAction::eNoAction, 0xFFFF, false, pdPASS, 5),
    (5, eNotifyAction::eNoAction, 0xFFFF, true, pdPASS, 5),
    (0x1, eNotifyAction::eSetBits, 0x4, false, pdPASS, 0x5),
    (0x1, eNotifyAction::eSetBits, 0x4, true, pdPASS, 0x5),
    (7, eNotifyAction::eIncrement, 0, false, pdPASS, 8),
    (7, eNotifyAction::eIncrement, 0, true, pdPASS, 8),
    (1, eNotifyAction::eSetValueWithOverwrite, 9, false, pdPASS, 9),
    (1, eNotifyAction::eSetValueWithOverwrite, 9, true, pdPASS, 9),
    (1, eNotifyAction::eSetValueWithoutOverwrite, 9, false, pdPASS, 9),
    (1, eNotifyAction::eSetValueWithoutOverwrite, 9, true, pdFAIL, 1),
];

static FAILURES: AtomicU32 = AtomicU32::new(u32::MAX);
static WAITER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static WOKEN_CODE: AtomicI32 = AtomicI32::new(-1);
static WOKEN_VALUE: AtomicU32 = AtomicU32::new(0);
static NOTIFIER_CODE: AtomicI32 = AtomicI32::new(-1);

fn run_row(me: TaskHandle_t, index: u32, row: &(u32, eNotifyAction, u32, bool, i32, u32)) -> bool {
    let (start, action, value, pending, code, after) = *row;
    let mut read = 0u32;
    // Set the start value, then leave it pending or consume the notification.
    let _ = xTaskGenericNotify(
        me,
        index,
        start,
        eNotifyAction::eSetValueWithOverwrite,
        core::ptr::null_mut(),
    );
    if !pending {
        let _ = xTaskGenericNotifyWait(index, 0, 0, &mut read, 0);
    }
    let got = xTaskGenericNotify(me, index, value, action, core::ptr::null_mut());
    let waited = xTaskGenericNotifyWait(index, 0, 0, &mut read, 0);
    got == code && waited == pdTRUE && read == after
}

extern "C" fn waiter(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    let mut failures = 0u32;
    for (bit, row) in ROWS.iter().enumerate() {
        if !run_row(me, 0, row) {
            failures |= 1 << bit;
        }
        if !run_row(me, LAST, row) {
            failures |= 1 << (bit + 16);
        }
    }
    FAILURES.store(failures, Ordering::SeqCst);
    // A notification from another task wakes this task from a blocking wait.
    let mut value = 0u32;
    let _ = xTaskGenericNotifyWait(0, 0, 0, &mut value, 0);
    WOKEN_CODE.store(
        xTaskGenericNotifyWait(0, 0, 0, &mut value, portMAX_DELAY),
        Ordering::SeqCst,
    );
    WOKEN_VALUE.store(value, Ordering::SeqCst);
    vTaskDelay(portMAX_DELAY);
}

extern "C" fn notifier(_arg: *mut c_void) {
    let task = WAITER.load(Ordering::SeqCst) as TaskHandle_t;
    let code = xTaskGenericNotify(
        task,
        0,
        0x77,
        eNotifyAction::eSetValueWithOverwrite,
        core::ptr::null_mut(),
    );
    NOTIFIER_CODE.store(code, Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn each_action_returns_the_reference_result() {
    let _guard = test_lock();
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    let code = xTaskCreate(Some(waiter), c"w".as_ptr(), 2048, core::ptr::null_mut(), 2, &mut handle);
    assert_eq!(code, pdPASS);
    WAITER.store(handle, Ordering::SeqCst);
    let code = xTaskCreate(
        Some(notifier),
        c"n".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(
        FAILURES.load(Ordering::SeqCst),
        0,
        "bit k: row k failed on index 0; bit 16+k: row k failed on index N-1"
    );
    assert_eq!(NOTIFIER_CODE.load(Ordering::SeqCst), pdPASS);
    assert_eq!(
        WOKEN_CODE.load(Ordering::SeqCst),
        pdTRUE,
        "the notify wakes a blocked waiter"
    );
    assert_eq!(WOKEN_VALUE.load(Ordering::SeqCst), 0x77);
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
fn notify_names_are_callable_from_c() {
    check_expansions(
        "ntf002",
        &[
            (
                "xTaskNotify(t, 5u, eSetBits)",
                "xTaskGenericNotify(t, 0, 5u, eSetBits, NULL)",
            ),
            (
                "xTaskNotifyIndexed(t, 0u, 5u, eSetBits)",
                "xTaskGenericNotify(t, 0u, 5u, eSetBits, NULL)",
            ),
        ],
    );
    let body = r#"BaseType_t use_names(TaskHandle_t t) {
    BaseType_t r = xTaskNotify(t, 1u, eNoAction);
    r += xTaskNotify(t, 2u, eSetBits);
    r += xTaskNotify(t, 0u, eIncrement);
    r += xTaskNotifyIndexed(t, 0u, 4u, eSetValueWithOverwrite);
    r += xTaskNotifyIndexed(t, 0u, 5u, eSetValueWithoutOverwrite);
    return r;
}"#;
    let _ = c_compile("ntf002", "-fsyntax-only", body);
}
