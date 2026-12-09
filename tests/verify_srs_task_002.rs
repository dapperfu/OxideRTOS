//! Host verification for SRS-TASK-002, written from the requirement text and STD-TASK-002.
//!
//! @relation(SRS-TASK-002)
//!
//! SRS-TASK-002: The OxideRTOS CSCI shall take the stack and task control block of a task created with
//! xTaskCreateStatic from the storage the caller provides.

use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use oxide_rtos::*;

const DEPTH: usize = 1024;
const WORD: u32 = 0xC0DE_F00D;

struct Store {
    tcb: UnsafeCell<StaticTask_t>,
    stack: UnsafeCell<[StackType_t; DEPTH]>,
}

// SAFETY: the kernel test lock serializes every use of this storage.
unsafe impl Sync for Store {}

static STORE: Store = Store {
    tcb: UnsafeCell::new(StaticTask_t { bytes: [0; 768] }),
    stack: UnsafeCell::new([0; DEPTH]),
};

static WORD_AT: AtomicUsize = AtomicUsize::new(0);

extern "C" fn writer(_arg: *mut c_void) {
    let mut local = core::hint::black_box(0u32);
    unsafe { core::ptr::write_volatile(&raw mut local, WORD) };
    WORD_AT.store(core::hint::black_box(&raw const local) as usize, SeqCst);
    vTaskEndScheduler();
    core::hint::black_box(local);
}

#[test]
fn static_task_uses_the_provided_task_control_block_and_stack() {
    let _guard = test_lock();
    WORD_AT.store(0, SeqCst);
    unsafe {
        (*STORE.tcb.get()).bytes.fill(0x3C);
        (*STORE.stack.get()).fill(0x3C3C_3C3C);
    }
    let malloc_fails = MALLOC_FAIL_HITS.load(SeqCst);
    let free_before = xPortGetFreeHeapSize();
    let handle = xTaskCreateStatic(
        Some(writer),
        c"static".as_ptr(),
        DEPTH as u32,
        core::ptr::null_mut(),
        1,
        STORE.stack.get().cast(),
        STORE.tcb.get(),
    );
    assert_eq!(handle, STORE.tcb.get().cast::<c_void>());
    assert_eq!(xPortGetFreeHeapSize(), free_before);
    vTaskStartScheduler();

    let base = STORE.stack.get() as usize;
    let end = base + DEPTH * core::mem::size_of::<StackType_t>();
    let at = WORD_AT.load(SeqCst);
    assert!(
        at >= base && at + 4 <= end,
        "task stack word {at:#x} outside provided stack {base:#x}..{end:#x}"
    );
    let read_back = unsafe { core::ptr::read_volatile(at as *const u32) };
    assert_eq!(read_back, WORD);
    assert_eq!(MALLOC_FAIL_HITS.load(SeqCst), malloc_fails);
}
