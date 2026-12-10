//! Host verification of xTaskNotifyStateClear and ulTaskNotifyValueClear with their indexed forms, written from the
//! requirement text and STD-NTF-005.
//!
//! @relation(SRS-NTF-005)

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use oxide_rtos::{
    configTASK_NOTIFICATION_ARRAY_ENTRIES, eNotifyAction, pdFAIL, pdFALSE, pdPASS, test_lock,
    ulTaskGenericNotifyValueClear, ulTaskNotifyValueClear, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate,
    xTaskGenericNotify, xTaskGenericNotifyStateClear, xTaskGenericNotifyWait, xTaskGetCurrentTaskHandle,
    xTaskGetTickCount, xTaskNotifyStateClear,
};

const N: usize = configTASK_NOTIFICATION_ARRAY_ENTRIES;
/// STD-NTF-005 uses index 1 for the indexed names. With one entry, index 0 is the only valid index.
const IDX: u32 = if N >= 2 { 1 } else { 0 };

static C: [AtomicI32; 6] = [const { AtomicI32::new(-1) }; 6];
static V: [AtomicU32; 8] = [const { AtomicU32::new(u32::MAX) }; 8];

fn read(index: u32) -> u32 {
    // A value clear of no bits returns the value and changes nothing.
    ulTaskGenericNotifyValueClear(core::ptr::null_mut(), index, 0)
}

extern "C" fn worker(_arg: *mut c_void) {
    let me = xTaskGetCurrentTaskHandle();
    // State clear on a pending notification, then on none pending.
    let _ = xTaskGenericNotify(
        me,
        0,
        0x0F,
        eNotifyAction::eSetValueWithOverwrite,
        core::ptr::null_mut(),
    );
    let start = xTaskGetTickCount();
    C[0].store(xTaskNotifyStateClear(core::ptr::null_mut()), Ordering::SeqCst);
    C[1].store(xTaskNotifyStateClear(me), Ordering::SeqCst);
    V[0].store(xTaskGetTickCount().wrapping_sub(start), Ordering::SeqCst);
    // After the state clear, a wait blocks for its timeout.
    let mut value = 0u32;
    let start = xTaskGetTickCount();
    C[2].store(xTaskGenericNotifyWait(0, 0, 0, &mut value, 3), Ordering::SeqCst);
    V[1].store(xTaskGetTickCount().wrapping_sub(start), Ordering::SeqCst);
    // Value clear returns the previous value and leaves the selected bits clear.
    V[2].store(ulTaskNotifyValueClear(core::ptr::null_mut(), 0x05), Ordering::SeqCst);
    V[3].store(read(0), Ordering::SeqCst);
    // Indexed names.
    let _ = xTaskGenericNotify(
        me,
        0,
        0x0F,
        eNotifyAction::eSetValueWithOverwrite,
        core::ptr::null_mut(),
    );
    let _ = xTaskGenericNotify(
        me,
        IDX,
        0xF0,
        eNotifyAction::eSetValueWithOverwrite,
        core::ptr::null_mut(),
    );
    C[3].store(xTaskGenericNotifyStateClear(me, IDX), Ordering::SeqCst);
    V[4].store(ulTaskGenericNotifyValueClear(me, IDX, 0x30), Ordering::SeqCst);
    V[5].store(read(IDX), Ordering::SeqCst);
    C[4].store(xTaskGenericNotifyWait(IDX, 0, 0, &mut value, 0), Ordering::SeqCst);
    if N >= 2 {
        // Index 0 is unchanged by the index-1 clears: still pending with 0x0F.
        C[5].store(xTaskGenericNotifyWait(0, 0, 0, &mut value, 0), Ordering::SeqCst);
        V[6].store(value, Ordering::SeqCst);
    }
    // Value clear with all bits selected leaves zero.
    V[7].store(ulTaskGenericNotifyValueClear(me, IDX, 0xFFFF_FFFF), Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn clears_affect_only_the_selected_state_bits_and_index() {
    let _guard = test_lock();
    let code = xTaskCreate(
        Some(worker),
        c"clr".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(
        C[0].load(Ordering::SeqCst),
        pdPASS,
        "state clear of a pending notification returns pdPASS"
    );
    assert_eq!(
        C[1].load(Ordering::SeqCst),
        pdFAIL,
        "state clear with none pending returns pdFAIL"
    );
    assert_eq!(V[0].load(Ordering::SeqCst), 0, "the clears do not block");
    assert_eq!(
        C[2].load(Ordering::SeqCst),
        pdFALSE,
        "after the state clear, the wait times out"
    );
    assert_eq!(V[1].load(Ordering::SeqCst), 3, "the wait blocks for its 3 ticks");
    assert_eq!(
        V[2].load(Ordering::SeqCst),
        0x0F,
        "value clear returns the previous value"
    );
    assert_eq!(
        V[3].load(Ordering::SeqCst),
        0x0A,
        "bits 0x05 are clear, the others remain"
    );
    assert_eq!(
        C[3].load(Ordering::SeqCst),
        pdPASS,
        "indexed state clear of a pending notification"
    );
    assert_eq!(
        V[4].load(Ordering::SeqCst),
        0xF0,
        "indexed value clear returns the previous value"
    );
    assert_eq!(
        V[5].load(Ordering::SeqCst),
        0xC0,
        "indexed value clear leaves bits 0x30 clear"
    );
    assert_eq!(
        C[4].load(Ordering::SeqCst),
        pdFALSE,
        "the indexed state clear removed the pending notification"
    );
    if N >= 2 {
        assert_eq!(
            C[5].load(Ordering::SeqCst),
            oxide_rtos::pdTRUE,
            "index 0 is still pending"
        );
        assert_eq!(V[6].load(Ordering::SeqCst), 0x0F, "index 0 value is unchanged");
    }
    assert_eq!(V[7].load(Ordering::SeqCst), 0xC0);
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
fn clear_names_are_callable_from_c() {
    check_expansions(
        "ntf005",
        &[
            (
                "xTaskNotifyStateClearIndexed(t, 0u)",
                "xTaskGenericNotifyStateClear(t, 0u)",
            ),
            (
                "ulTaskNotifyValueClearIndexed(t, 0u, 5u)",
                "ulTaskGenericNotifyValueClear(t, 0u, 5u)",
            ),
        ],
    );
    let body = r#"uint32_t use_names(TaskHandle_t t) {
    BaseType_t r = xTaskNotifyStateClear(t);
    r += xTaskNotifyStateClearIndexed(t, 0u);
    uint32_t v = ulTaskNotifyValueClear(t, 5u);
    v += ulTaskNotifyValueClearIndexed(t, 0u, 5u);
    return v + (uint32_t)r;
}"#;
    let _ = c_compile("ntf005", "-fsyntax-only", body);
}
