//! Host verification of xTaskNotifyWait and its indexed form, written from the requirement text and STD-NTF-003.
//!
//! @relation(SRS-NTF-003)

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    configTASK_NOTIFICATION_ARRAY_ENTRIES, eNotifyAction, pdFALSE, pdPASS, pdTRUE, portMAX_DELAY, test_lock,
    ulTaskGenericNotifyValueClear, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate, xTaskGenericNotify,
    xTaskGenericNotifyWait, xTaskGetCurrentTaskHandle, xTaskGetTickCount, xTaskNotifyWait, TaskHandle_t,
};

const LAST: u32 = (configTASK_NOTIFICATION_ARRAY_ENTRIES - 1) as u32;
const ENTRY: u32 = 0x0F;
const EXIT: u32 = 0xF0;

static WAITER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static NOTIFIER_RAN: AtomicBool = AtomicBool::new(false);
static RETURNED_EARLY: AtomicBool = AtomicBool::new(true);
static SEEN_BY_NOTIFIER: AtomicU32 = AtomicU32::new(0);
static WAIT_CODE: AtomicI32 = AtomicI32::new(-1);
static WAIT_VALUE: AtomicU32 = AtomicU32::new(0);
static AFTER_VALUE: AtomicU32 = AtomicU32::new(0);
static TIMEOUT_CODE: AtomicI32 = AtomicI32::new(-1);
static TIMEOUT_TICKS: AtomicU32 = AtomicU32::new(0);
static TIMEOUT_VALUE: AtomicU32 = AtomicU32::new(0);
static TIMEOUT_AFTER: AtomicU32 = AtomicU32::new(0);
static PENDING_CODE: AtomicI32 = AtomicI32::new(-1);
static PENDING_TICKS: AtomicU32 = AtomicU32::new(u32::MAX);
static PENDING_VALUE: AtomicU32 = AtomicU32::new(0);
static ZERO_CODE: AtomicI32 = AtomicI32::new(-1);
static ZERO_VALUE: AtomicU32 = AtomicU32::new(0);
static INDEXED_CODE: AtomicI32 = AtomicI32::new(-1);
static INDEXED_TICKS: AtomicU32 = AtomicU32::new(0);
static INDEXED_PENDING: AtomicI32 = AtomicI32::new(-1);
static INDEXED_VALUE: AtomicU32 = AtomicU32::new(0);
static NOTIFIER_CODE: AtomicI32 = AtomicI32::new(-1);

fn set_value(me: TaskHandle_t, index: u32, value: u32) {
    let mut read = 0u32;
    let _ = xTaskGenericNotify(
        me,
        index,
        value,
        eNotifyAction::eSetValueWithOverwrite,
        core::ptr::null_mut(),
    );
    let _ = xTaskGenericNotifyWait(index, 0, 0, &mut read, 0);
}

fn read_value(index: u32) -> u32 {
    // A value clear of no bits returns the value and changes nothing.
    ulTaskGenericNotifyValueClear(core::ptr::null_mut(), index, 0)
}

extern "C" fn waiter(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    let mut value = 0u32;

    // Run 1: notified. Entry bits clear before the block, exit bits clear after the notification.
    set_value(me, 0, 0xFF);
    WAIT_CODE.store(
        xTaskNotifyWait(ENTRY, EXIT, &mut value, portMAX_DELAY),
        Ordering::SeqCst,
    );
    RETURNED_EARLY.store(!NOTIFIER_RAN.load(Ordering::SeqCst), Ordering::SeqCst);
    WAIT_VALUE.store(value, Ordering::SeqCst);
    AFTER_VALUE.store(read_value(0), Ordering::SeqCst);

    // Run 2: timeout of 6 ticks with no notify.
    set_value(me, 0, 0xAB);
    let start = xTaskGetTickCount();
    TIMEOUT_CODE.store(xTaskNotifyWait(0, 0xFFFF_FFFF, &mut value, 6), Ordering::SeqCst);
    TIMEOUT_TICKS.store(xTaskGetTickCount().wrapping_sub(start), Ordering::SeqCst);
    TIMEOUT_VALUE.store(value, Ordering::SeqCst);
    TIMEOUT_AFTER.store(read_value(0), Ordering::SeqCst);

    // Boundary: a notification already pending returns at once.
    let _ = xTaskGenericNotify(
        me,
        0,
        0x3C,
        eNotifyAction::eSetValueWithOverwrite,
        core::ptr::null_mut(),
    );
    let start = xTaskGetTickCount();
    PENDING_CODE.store(xTaskNotifyWait(0x0C, 0, &mut value, 6), Ordering::SeqCst);
    PENDING_TICKS.store(xTaskGetTickCount().wrapping_sub(start), Ordering::SeqCst);
    PENDING_VALUE.store(value, Ordering::SeqCst);

    // No notification pending and no wait time: pdFALSE, and the current value is written out.
    set_value(me, 0, 0x66);
    value = 0;
    ZERO_CODE.store(xTaskNotifyWait(0, 0, &mut value, 0), Ordering::SeqCst);
    ZERO_VALUE.store(value, Ordering::SeqCst);

    // Indexed form on index N-1: timeout, then a pending notification.
    set_value(me, LAST, 0x5A);
    let start = xTaskGetTickCount();
    INDEXED_CODE.store(xTaskGenericNotifyWait(LAST, 0x0A, 0, &mut value, 3), Ordering::SeqCst);
    INDEXED_TICKS.store(xTaskGetTickCount().wrapping_sub(start), Ordering::SeqCst);
    let _ = xTaskGenericNotify(me, LAST, 0x80, eNotifyAction::eSetBits, core::ptr::null_mut());
    INDEXED_PENDING.store(xTaskGenericNotifyWait(LAST, 0, 0xFF, &mut value, 3), Ordering::SeqCst);
    INDEXED_VALUE.store(value, Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn notifier(_arg: *mut c_void) {
    let task = WAITER.load(Ordering::SeqCst) as TaskHandle_t;
    let mut seen = 0u32;
    NOTIFIER_RAN.store(true, Ordering::SeqCst);
    let code = xTaskGenericNotify(task, 0, 0x100, eNotifyAction::eSetBits, &mut seen);
    NOTIFIER_CODE.store(code, Ordering::SeqCst);
    SEEN_BY_NOTIFIER.store(seen, Ordering::SeqCst);
    vTaskDelay(portMAX_DELAY);
}

fn check<T: PartialEq + core::fmt::Debug>(bad: &mut Vec<String>, got: T, want: T, what: &str) {
    if got != want {
        bad.push(format!("{what}: expected {want:?}, got {got:?}"));
    }
}

#[test]
fn wait_clears_entry_and_exit_bits_and_times_out() {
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
    let mut bad = Vec::new();

    check(
        &mut bad,
        SEEN_BY_NOTIFIER.load(Ordering::SeqCst),
        0xF0,
        "entry bits 0x0F are clear before the block",
    );
    assert!(
        !RETURNED_EARLY.load(Ordering::SeqCst),
        "the waiter blocks until the notification arrives"
    );
    check(&mut bad, NOTIFIER_CODE.load(Ordering::SeqCst), pdPASS, "NOTIFIER_CODE");
    check(&mut bad, WAIT_CODE.load(Ordering::SeqCst), pdTRUE, "WAIT_CODE");
    check(
        &mut bad,
        WAIT_VALUE.load(Ordering::SeqCst),
        0x1F0,
        "the value is returned before the exit clear",
    );
    check(
        &mut bad,
        AFTER_VALUE.load(Ordering::SeqCst),
        0x100,
        "exit bits 0xF0 are clear afterward",
    );

    check(
        &mut bad,
        TIMEOUT_CODE.load(Ordering::SeqCst),
        pdFALSE,
        "the timeout returns pdFALSE",
    );
    check(
        &mut bad,
        TIMEOUT_TICKS.load(Ordering::SeqCst),
        6,
        "the timeout lasts 6 ticks",
    );
    check(&mut bad, TIMEOUT_VALUE.load(Ordering::SeqCst), 0xAB, "TIMEOUT_VALUE");
    check(
        &mut bad,
        TIMEOUT_AFTER.load(Ordering::SeqCst),
        0xAB,
        "exit bits are not cleared on a timeout",
    );

    check(&mut bad, PENDING_CODE.load(Ordering::SeqCst), pdTRUE, "PENDING_CODE");
    check(
        &mut bad,
        PENDING_TICKS.load(Ordering::SeqCst),
        0,
        "a pending notification does not block",
    );
    check(
        &mut bad,
        PENDING_VALUE.load(Ordering::SeqCst),
        0x3C,
        "entry bits are cleared only when no notification is pending",
    );
    check(&mut bad, ZERO_CODE.load(Ordering::SeqCst), pdFALSE, "ZERO_CODE");
    check(
        &mut bad,
        ZERO_VALUE.load(Ordering::SeqCst),
        0x66,
        "the current value is written out with no notification",
    );

    check(&mut bad, INDEXED_CODE.load(Ordering::SeqCst), pdFALSE, "INDEXED_CODE");
    check(
        &mut bad,
        INDEXED_TICKS.load(Ordering::SeqCst),
        3,
        "the indexed timeout lasts 3 ticks",
    );
    check(
        &mut bad,
        INDEXED_PENDING.load(Ordering::SeqCst),
        pdTRUE,
        "INDEXED_PENDING",
    );
    check(
        &mut bad,
        INDEXED_VALUE.load(Ordering::SeqCst),
        0xD0,
        "entry bits 0x0A were cleared from 0x5A, then 0x80 set",
    );
    assert!(bad.is_empty(), "{}", bad.join("\n"));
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
fn wait_names_are_callable_from_c() {
    check_expansions(
        "ntf003",
        &[(
            "xTaskNotifyWaitIndexed(0u, 1u, 2u, &v, 6u)",
            "xTaskGenericNotifyWait(0u, 1u, 2u, &v, 6u)",
        )],
    );
    let body = r#"BaseType_t use_names(void) {
    uint32_t v = 0u;
    BaseType_t r = xTaskNotifyWait(0x0Fu, 0xF0u, &v, 6u);
    r += xTaskNotifyWaitIndexed(0u, 0x0Fu, 0xF0u, &v, 6u);
    return r + (BaseType_t)v;
}"#;
    let _ = c_compile("ntf003", "-fsyntax-only", body);
}
