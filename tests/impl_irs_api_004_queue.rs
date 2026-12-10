//! Host checks written from the text of IRS-API-004, for the queue.h and semphr.h names.
//!
//! A C file uses each added name. It is compiled with the host C compiler, and
//! every symbol it needs must be one this kernel exports. The added services
//! are then checked against the reference behavior.
//!
//! @relation(IRS-API-004)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{
    pdFALSE, pdPASS, pdTRUE, test_lock, uxQueueGetQueueItemSize, uxQueueGetQueueLength, uxQueueMessagesWaiting,
    uxQueueMessagesWaitingFromISR, vPortSimulateInterruptEnter, vPortSimulateInterruptExit, vTaskEndScheduler,
    vTaskStartScheduler, xQueueAddToSet, xQueueCreate, xQueueCreateCountingSemaphore,
    xQueueCreateCountingSemaphoreStatic, xQueueCreateMutex, xQueueCreateMutexStatic, xQueueCreateSetStatic,
    xQueueGenericCreate, xQueueGenericCreateStatic, xQueueGenericGetStaticBuffers, xQueueGenericReset,
    xQueueGiveFromISR, xQueueGiveMutexRecursive, xQueueIsQueueEmptyFromISR, xQueueIsQueueFullFromISR,
    xQueuePeekFromISR, xQueueSelectFromSetFromISR, xQueueSemaphoreTake, xQueueSend, xQueueTakeMutexRecursive,
    xTaskCreate, QueueHandle_t, StaticQueue_t,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

const SOURCE: &str = r#"
#include "FreeRTOS.h"
#include "queue.h"
#include "semphr.h"
StaticSemaphore_t sem_buffer;
StaticQueue_t queue_buffer;
uint8_t storage[16];
uint8_t kinds[] = { queueQUEUE_TYPE_BASE, queueQUEUE_TYPE_MUTEX, queueQUEUE_TYPE_COUNTING_SEMAPHORE,
                    queueQUEUE_TYPE_BINARY_SEMAPHORE, queueQUEUE_TYPE_RECURSIVE_MUTEX, queueQUEUE_TYPE_SET };
void use_queue_names(QueueHandle_t q, void *item, BaseType_t *w) {
    uint8_t *got_storage;
    StaticQueue_t *got_queue;
    StaticSemaphore_t *got_sem;
    SemaphoreHandle_t s;
    (void)xQueueGenericCreate(2, 4, queueQUEUE_TYPE_BASE);
    (void)xQueueGenericCreateStatic(4, 4, storage, &queue_buffer, queueQUEUE_TYPE_BASE);
    (void)xQueueCreateMutex(queueQUEUE_TYPE_MUTEX);
    (void)xQueueCreateMutexStatic(queueQUEUE_TYPE_MUTEX, &queue_buffer);
    (void)xQueueCreateCountingSemaphore(3, 1);
    (void)xQueueCreateCountingSemaphoreStatic(3, 1, &sem_buffer);
    (void)xQueueCreateSetStatic(2, storage, &queue_buffer);
    (void)xQueueGetStaticBuffers(q, &got_storage, &got_queue);
    (void)xQueueGenericReset(q, pdFALSE);
    (void)uxQueueGetQueueItemSize(q);
    (void)uxQueueGetQueueLength(q);
    (void)uxQueueMessagesWaitingFromISR(q);
    (void)xQueueIsQueueEmptyFromISR(q);
    (void)xQueueIsQueueFullFromISR(q);
    (void)xQueuePeekFromISR(q, item);
    (void)xQueueGiveFromISR(q, w);
    (void)xQueueSemaphoreTake(q, 0);
    (void)xQueueTakeMutexRecursive(q, 0);
    (void)xQueueGiveMutexRecursive(q);
    (void)xQueueSelectFromSetFromISR(q);
    (void)xQueueSendToFrontFromISR(q, item, w);
    (void)xQueueSendToBackFromISR(q, item, w);
    (void)xQueueOverwriteFromISR(q, item, w);
    (void)xQueueSendFromISR(q, item, w);
    vSemaphoreCreateBinary(s);
    (void)xSemaphoreTakeFromISR(s, w);
    (void)uxSemaphoreGetCount(s);
    (void)uxSemaphoreGetCountFromISR(s);
    (void)xSemaphoreGetStaticBuffer(s, &got_sem);
    (void)(semBINARY_SEMAPHORE_QUEUE_LENGTH + semSEMAPHORE_QUEUE_ITEM_LENGTH + semGIVE_BLOCK_TIME);
    vSemaphoreDelete(s);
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
fn every_queue_and_semphr_name_compiles_and_resolves_to_an_exported_symbol() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let exported = exports(&root);
    let needed = undefined_symbols(&root, "impl_irs_api_004_queue", SOURCE);
    assert!(!needed.is_empty());
    let missing: Vec<_> = needed.difference(&exported).collect();
    assert!(missing.is_empty(), "not exported: {missing:?}");
}

fn object() -> StaticQueue_t {
    StaticQueue_t { bytes: [0; 768] }
}

#[test]
fn generic_creation_follows_the_type_code() {
    let _guard = test_lock();
    let queue = xQueueGenericCreate(3, 4, 0);
    assert_eq!(uxQueueGetQueueLength(queue), 3);
    assert_eq!(uxQueueGetQueueItemSize(queue), 4);
    let counting = xQueueGenericCreate(3, 0, 2);
    assert_eq!(uxQueueMessagesWaiting(counting), 0);
    let mut buffer = object();
    let mut storage = [0u8; 8];
    let fixed = xQueueGenericCreateStatic(2, 4, storage.as_mut_ptr(), &mut buffer, 0);
    let mut got_storage: *mut u8 = core::ptr::null_mut();
    let mut got_object: *mut StaticQueue_t = core::ptr::null_mut();
    assert_eq!(
        xQueueGenericGetStaticBuffers(fixed, &mut got_storage, &mut got_object),
        pdTRUE
    );
    assert_eq!(got_storage, storage.as_mut_ptr());
    assert_eq!(got_object, &mut buffer as *mut StaticQueue_t);
    assert_eq!(
        xQueueGenericGetStaticBuffers(queue, &mut got_storage, &mut got_object),
        pdFALSE
    );
}

static RESULTS: AtomicU32 = AtomicU32::new(0);

fn check(index: u32, ok: bool) {
    if !ok {
        RESULTS.fetch_or(1 << index, Ordering::SeqCst);
    }
}

extern "C" fn semaphores(_arg: *mut c_void) {
    let counting = xQueueCreateCountingSemaphore(3, 2);
    check(0, uxQueueMessagesWaitingFromISR(counting) == 2);
    let mut buffer = object();
    let counting_static = xQueueCreateCountingSemaphoreStatic(3, 1, &mut buffer);
    check(1, xQueueSemaphoreTake(counting_static, 0) == pdPASS);
    check(2, xQueueSemaphoreTake(counting_static, 0) == pdFALSE);
    let recursive = xQueueCreateMutex(4);
    check(3, xQueueTakeMutexRecursive(recursive, 0) == pdPASS);
    check(4, xQueueTakeMutexRecursive(recursive, 0) == pdPASS);
    check(5, xQueueGiveMutexRecursive(recursive) == pdPASS);
    check(6, xQueueGiveMutexRecursive(recursive) == pdPASS);
    check(7, xQueueGiveMutexRecursive(recursive) == pdFALSE);
    let mut mutex_buffer = object();
    let mutex = xQueueCreateMutexStatic(1, &mut mutex_buffer);
    check(8, xQueueSemaphoreTake(mutex, 0) == pdPASS);
    check(9, xQueueSemaphoreTake(mutex, 0) == pdFALSE);
    vTaskEndScheduler();
}

#[test]
fn semaphore_and_mutex_forms_take_and_give() {
    let _guard = test_lock();
    RESULTS.store(0, Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(semaphores),
            c"s".as_ptr(),
            4096,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(RESULTS.load(Ordering::SeqCst), 0, "failed checks bitmask");
}

#[test]
fn interrupt_queries_peek_give_and_select_do_not_block() {
    let _guard = test_lock();
    let queue = xQueueCreate(1, 4);
    let mut set_buffer = object();
    let mut set_storage = [0u8; 2 * core::mem::size_of::<usize>()];
    let set = xQueueCreateSetStatic(2, set_storage.as_mut_ptr(), &mut set_buffer);
    assert!(!set.is_null());
    assert_eq!(xQueueAddToSet(queue, set), pdPASS);
    let sem = xQueueGenericCreate(1, 0, 3);
    assert_eq!(xQueueIsQueueEmptyFromISR(queue), pdTRUE);
    let item = 42u32;
    assert_eq!(xQueueSend(queue, (&item as *const u32).cast(), 0), pdPASS);
    assert_eq!(xQueueIsQueueFullFromISR(queue), pdTRUE);
    vPortSimulateInterruptEnter();
    let mut out = 0u32;
    let peeked = xQueuePeekFromISR(queue, (&mut out as *mut u32).cast());
    let mut woken = pdFALSE;
    let given = xQueueGiveFromISR(sem, &mut woken);
    let selected: QueueHandle_t = xQueueSelectFromSetFromISR(set);
    vPortSimulateInterruptExit();
    assert_eq!(peeked, pdPASS);
    assert_eq!(out, 42);
    assert_eq!(uxQueueMessagesWaiting(queue), 1);
    assert_eq!(given, pdPASS);
    assert_eq!(uxQueueMessagesWaiting(sem), 1);
    assert_eq!(selected, queue);
    assert_eq!(xQueueGenericReset(queue, pdFALSE), pdPASS);
    assert_eq!(xQueueIsQueueEmptyFromISR(queue), pdTRUE);
}
