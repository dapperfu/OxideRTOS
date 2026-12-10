//! Host checks written from the text of IRS-API-004, for the stream_buffer.h
//! and message_buffer.h names.
//!
//! A C file uses each added name. It is compiled with the host C compiler, and
//! every symbol it needs must be one this kernel exports. The added services
//! are then checked against the reference behavior.
//!
//! @relation(IRS-API-004)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use oxide_rtos::{
    pdFAIL, pdFALSE, pdPASS, pdTRUE, test_lock, uxStreamBufferGetStreamBufferNotificationIndex,
    vPortSimulateInterruptEnter, vPortSimulateInterruptExit, vStreamBufferSetStreamBufferNotificationIndex, vTaskDelay,
    vTaskEndScheduler, vTaskStartScheduler, xMessageBufferSend, xStreamBufferCreate, xStreamBufferCreateStatic,
    xStreamBufferGenericCreate, xStreamBufferGenericCreateStatic, xStreamBufferGetStaticBuffers, xStreamBufferIsEmpty,
    xStreamBufferIsFull, xStreamBufferNextMessageLengthBytes, xStreamBufferReceive,
    xStreamBufferReceiveCompletedFromISR, xStreamBufferReset, xStreamBufferResetFromISR, xStreamBufferSend,
    xStreamBufferSendCompletedFromISR, xStreamBufferSpacesAvailable, xTaskCreate, StaticStreamBuffer_t,
    StreamBufferHandle_t,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

const SOURCE: &str = r#"
#include "FreeRTOS.h"
#include "message_buffer.h"
StaticStreamBuffer_t object;
StaticMessageBuffer_t message_object;
uint8_t storage[32];
BaseType_t kinds[] = { sbTYPE_STREAM_BUFFER, sbTYPE_MESSAGE_BUFFER, sbTYPE_STREAM_BATCHING_BUFFER };
void use_buffer_names(StreamBufferHandle_t s, MessageBufferHandle_t m, void *data, BaseType_t *w) {
    uint8_t *got_storage;
    StaticStreamBuffer_t *got_object;
    (void)xStreamBufferGenericCreate(16, 1, sbTYPE_STREAM_BUFFER, NULL, NULL);
    (void)xStreamBufferGenericCreateStatic(16, 1, sbTYPE_STREAM_BUFFER, storage, &object, NULL, NULL);
    (void)xStreamBatchingBufferCreate(16, 4);
    (void)xStreamBatchingBufferCreateStatic(16, 4, storage, &object);
    (void)xStreamBufferGetStaticBuffers(s, &got_storage, &got_object);
    (void)xStreamBufferIsFull(s);
    (void)xStreamBufferIsEmpty(s);
    (void)xStreamBufferReset(s);
    (void)xStreamBufferResetFromISR(s);
    (void)xStreamBufferSpacesAvailable(s);
    (void)xStreamBufferNextMessageLengthBytes(s);
    (void)xStreamBufferSendCompletedFromISR(s, w);
    (void)xStreamBufferReceiveCompletedFromISR(s, w);
    vStreamBufferSetStreamBufferNotificationIndex(s, uxStreamBufferGetStreamBufferNotificationIndex(s));
    (void)xMessageBufferCreateStatic(32, storage, &message_object);
    (void)xMessageBufferGetStaticBuffers(m, &got_storage, &got_object);
    (void)xMessageBufferSendFromISR(m, data, 1, w);
    (void)xMessageBufferReceiveFromISR(m, data, 1, w);
    (void)xMessageBufferIsFull(m);
    (void)xMessageBufferIsEmpty(m);
    (void)xMessageBufferReset(m);
    (void)xMessageBufferResetFromISR(m);
    (void)xMessageBufferSpaceAvailable(m);
    (void)xMessageBufferSpacesAvailable(m);
    (void)xMessageBufferNextLengthBytes(m);
    (void)xMessageBufferSendCompletedFromISR(m, w);
    (void)xMessageBufferReceiveCompletedFromISR(m, w);
    vMessageBufferDelete(m);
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
fn every_buffer_name_compiles_and_resolves_to_an_exported_symbol() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let exported = exports(&root);
    let needed = undefined_symbols(&root, "impl_irs_api_004_buffers", SOURCE);
    assert!(!needed.is_empty());
    let missing: Vec<_> = needed.difference(&exported).collect();
    assert!(missing.is_empty(), "not exported: {missing:?}");
}

fn send(stream: StreamBufferHandle_t, len: usize, wait: u32) -> usize {
    let data = [7u8; 16];
    xStreamBufferSend(stream, data.as_ptr().cast(), len, wait)
}

fn receive(stream: StreamBufferHandle_t, wait: u32) -> usize {
    let mut out = [0u8; 16];
    xStreamBufferReceive(stream, out.as_mut_ptr().cast(), out.len(), wait)
}

#[test]
fn the_buffer_queries_and_reset_follow_the_reference() {
    let _guard = test_lock();
    let stream = xStreamBufferCreate(8, 1);
    assert_eq!(xStreamBufferIsEmpty(stream), pdTRUE);
    assert_eq!(xStreamBufferIsFull(stream), pdFALSE);
    assert_eq!(xStreamBufferSpacesAvailable(stream), 8);
    assert_eq!(send(stream, 8, 0), 8);
    assert_eq!(xStreamBufferIsFull(stream), pdTRUE);
    assert_eq!(xStreamBufferSpacesAvailable(stream), 0);
    assert_eq!(xStreamBufferNextMessageLengthBytes(stream), 0);
    assert_eq!(xStreamBufferReset(stream), pdPASS);
    assert_eq!(xStreamBufferIsEmpty(stream), pdTRUE);
    assert_eq!(send(stream, 3, 0), 3);
    assert_eq!(xStreamBufferResetFromISR(stream), pdPASS);
    assert_eq!(xStreamBufferSpacesAvailable(stream), 8);
    assert_eq!(uxStreamBufferGetStreamBufferNotificationIndex(stream), 0);
    vStreamBufferSetStreamBufferNotificationIndex(stream, 0);
    assert_eq!(uxStreamBufferGetStreamBufferNotificationIndex(stream), 0);

    let message = xStreamBufferGenericCreate(32, 0, 1, None, None);
    let data = [1u8, 2, 3];
    assert_eq!(xMessageBufferSend(message, data.as_ptr().cast(), 3, 0), 3);
    assert_eq!(xStreamBufferNextMessageLengthBytes(message), 3);
    assert_eq!(xStreamBufferIsEmpty(message), pdFALSE);
}

#[test]
fn static_buffers_are_returned_only_for_caller_storage() {
    let _guard = test_lock();
    let mut object = StaticStreamBuffer_t { bytes: [0; 256] };
    let mut storage = [0u8; 16];
    let fixed = xStreamBufferCreateStatic(16, 1, storage.as_mut_ptr(), &mut object);
    let mut got_storage: *mut u8 = core::ptr::null_mut();
    let mut got_object: *mut StaticStreamBuffer_t = core::ptr::null_mut();
    assert_eq!(
        xStreamBufferGetStaticBuffers(fixed, &mut got_storage, &mut got_object),
        pdTRUE
    );
    assert_eq!(got_storage, storage.as_mut_ptr());
    assert_eq!(got_object, &mut object as *mut StaticStreamBuffer_t);
    assert_eq!(
        xStreamBufferGetStaticBuffers(xStreamBufferCreate(8, 1), &mut got_storage, &mut got_object),
        pdFALSE
    );

    let mut message_object = StaticStreamBuffer_t { bytes: [0; 256] };
    let mut message_storage = [0u8; 32];
    let message =
        xStreamBufferGenericCreateStatic(32, 0, 1, message_storage.as_mut_ptr(), &mut message_object, None, None);
    let data = [9u8; 5];
    assert_eq!(xMessageBufferSend(message, data.as_ptr().cast(), 5, 0), 5);
    assert_eq!(xStreamBufferNextMessageLengthBytes(message), 5);
}

#[test]
fn a_batching_buffer_reads_only_above_the_trigger_level() {
    let _guard = test_lock();
    let batch = xStreamBufferGenericCreate(16, 4, 2, None, None);
    assert_eq!(send(batch, 4, 0), 4);
    assert_eq!(receive(batch, 0), 0);
    assert_eq!(send(batch, 1, 0), 1);
    assert_eq!(receive(batch, 0), 5);
}

static BUFFER: AtomicUsize = AtomicUsize::new(0);
static SEEN: [AtomicU32; 6] = [const { AtomicU32::new(u32::MAX) }; 6];

extern "C" fn batch_reader(_arg: *mut c_void) {
    let batch = BUFFER.load(Ordering::SeqCst) as StreamBufferHandle_t;
    // Two bytes stay below the trigger level for the whole wait, so the reference reads nothing.
    SEEN[0].store(receive(batch, 3) as u32, Ordering::SeqCst);
    // Four bytes equal the trigger level and do not wake the reader; the fifth does.
    SEEN[1].store(receive(batch, 50) as u32, Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn batch_writer(_arg: *mut c_void) {
    let batch = BUFFER.load(Ordering::SeqCst) as StreamBufferHandle_t;
    send(batch, 2, 0);
    vTaskDelay(5);
    send(batch, 2, 0);
    vTaskDelay(1);
    // The reader has not read the four stored bytes.
    SEEN[2].store(xStreamBufferSpacesAvailable(batch) as u32, Ordering::SeqCst);
    send(batch, 1, 0);
    loop {
        vTaskDelay(1);
    }
}

#[test]
fn a_batching_reader_waits_for_more_than_the_trigger_level() {
    let _guard = test_lock();
    for value in &SEEN {
        value.store(u32::MAX, Ordering::SeqCst);
    }
    BUFFER.store(
        xStreamBufferGenericCreate(16, 4, 2, None, None) as usize,
        Ordering::SeqCst,
    );
    assert_eq!(
        xTaskCreate(
            Some(batch_reader),
            c"r".as_ptr(),
            4096,
            core::ptr::null_mut(),
            2,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    assert_eq!(
        xTaskCreate(
            Some(batch_writer),
            c"w".as_ptr(),
            4096,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(SEEN[0].load(Ordering::SeqCst), 0);
    assert_eq!(SEEN[2].load(Ordering::SeqCst), 12);
    // The reader got 2 + 2 + 1 once more than 4 bytes were stored.
    assert_eq!(SEEN[1].load(Ordering::SeqCst), 5);
}

extern "C" fn waiting_reader(_arg: *mut c_void) {
    let stream = BUFFER.load(Ordering::SeqCst) as StreamBufferHandle_t;
    SEEN[3].store(receive(stream, 50) as u32, Ordering::SeqCst);
    loop {
        vTaskDelay(1);
    }
}

extern "C" fn completer(_arg: *mut c_void) {
    let stream = BUFFER.load(Ordering::SeqCst) as StreamBufferHandle_t;
    // Two bytes stay below the trigger level of 8, so the send does not wake the reader.
    send(stream, 2, 0);
    SEEN[4].store(xStreamBufferReset(stream) as u32, Ordering::SeqCst);
    vPortSimulateInterruptEnter();
    let mut woken = pdFALSE;
    let done = xStreamBufferSendCompletedFromISR(stream, &mut woken);
    let none = xStreamBufferReceiveCompletedFromISR(stream, core::ptr::null_mut());
    vPortSimulateInterruptExit();
    vTaskDelay(1);
    SEEN[5].store(
        u32::from(done == pdTRUE && woken == pdTRUE && none == pdFALSE),
        Ordering::SeqCst,
    );
    vTaskEndScheduler();
}

#[test]
fn a_send_completed_call_wakes_the_waiting_reader() {
    let _guard = test_lock();
    for value in &SEEN {
        value.store(u32::MAX, Ordering::SeqCst);
    }
    BUFFER.store(xStreamBufferCreate(16, 8) as usize, Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(waiting_reader),
            c"r".as_ptr(),
            4096,
            core::ptr::null_mut(),
            2,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    assert_eq!(
        xTaskCreate(
            Some(completer),
            c"c".as_ptr(),
            4096,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(
        SEEN[4].load(Ordering::SeqCst),
        pdFAIL as u32,
        "reset with a waiting reader"
    );
    assert_eq!(SEEN[3].load(Ordering::SeqCst), 2);
    assert_eq!(SEEN[5].load(Ordering::SeqCst), 1);
}
