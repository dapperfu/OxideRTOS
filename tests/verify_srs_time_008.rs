//! Host verification for SRS-TIME-008, written from the requirement text and STD-TIME-008.
//!
//! @relation(SRS-TIME-008)
//!
//! SRS-TIME-008: The OxideRTOS CSCI shall apply priority inheritance to a mutex holder for the duration
//! of ownership, matching the FreeRTOS Kernel V11.3.3 mutex reference, so that the holder runs at the
//! priority of the highest waiter until it releases the mutex.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static MUTEX: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static HIGH_DONE: AtomicU32 = AtomicU32::new(0);

static LOG: [AtomicU32; 64] = [const { AtomicU32::new(0) }; 64];
static LEN: AtomicU32 = AtomicU32::new(0);

fn note(value: u32) {
    let index = LEN.fetch_add(1, SeqCst) as usize;
    if index < LOG.len() {
        LOG[index].store(value, SeqCst);
    }
}

fn notes() -> Vec<u32> {
    let count = (LEN.load(SeqCst) as usize).min(LOG.len());
    LOG[..count].iter().map(|slot| slot.load(SeqCst)).collect()
}

fn spawn(entry: extern "C" fn(*mut c_void), label: &CStr, priority: u32) -> TaskHandle_t {
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(
            Some(entry),
            label.as_ptr(),
            1024,
            core::ptr::null_mut(),
            priority,
            &mut handle
        ),
        pdPASS
    );
    handle
}

// Log codes: 1x low, 2x medium, 3x high. Priorities seen by the holder are logged as 50 + priority.
// Tasks are readied with vTaskResume so the only blocking in the scenario is the mutex itself.

static HIGH: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static MEDIUM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

extern "C" fn high(_arg: *mut c_void) {
    vTaskSuspend(core::ptr::null_mut());
    note(30);
    let _ = xSemaphoreTake(MUTEX.load(SeqCst), portMAX_DELAY);
    note(31);
    let _ = xSemaphoreGive(MUTEX.load(SeqCst));
    HIGH_DONE.store(1, SeqCst);
    vTaskSuspend(core::ptr::null_mut());
}

extern "C" fn medium(_arg: *mut c_void) {
    vTaskSuspend(core::ptr::null_mut());
    note(20);
    // The high task becomes ready and takes the held mutex.
    vTaskResume(HIGH.load(SeqCst));
    // Ready and spinning: without inheritance this task would starve the holder.
    let mut guard = 0;
    while HIGH_DONE.load(SeqCst) == 0 && guard < 200 {
        xPortSysTickHandler();
        guard += 1;
    }
    note(21);
    vTaskSuspend(core::ptr::null_mut());
}

extern "C" fn low(_arg: *mut c_void) {
    let _ = xSemaphoreTake(MUTEX.load(SeqCst), portMAX_DELAY);
    note(10);
    note(50 + uxTaskPriorityGet(core::ptr::null_mut()));
    // The medium task becomes ready and preempts the holder.
    vTaskResume(MEDIUM.load(SeqCst));
    note(11);
    note(50 + uxTaskPriorityGet(core::ptr::null_mut()));
    let _ = xSemaphoreGive(MUTEX.load(SeqCst));
    note(12);
    note(50 + uxTaskPriorityGet(core::ptr::null_mut()));
    vTaskEndScheduler();
}

#[test]
fn the_holder_inherits_the_waiter_priority_until_it_gives() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    HIGH_DONE.store(0, SeqCst);
    MUTEX.store(xSemaphoreCreateMutex(), SeqCst);
    HIGH.store(spawn(high, c"high", 3), SeqCst);
    MEDIUM.store(spawn(medium, c"medium", 2), SeqCst);
    spawn(low, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(
        notes(),
        vec![
            10, 51, // low holds the mutex at its own priority
            20, // medium becomes ready and preempts low
            30, // high becomes ready, preempts medium, and blocks on the mutex
            11, 53, // low runs ahead of medium at the high priority
            31, // the give hands the mutex to high, which runs at once
            21, // medium runs once high is done
            12, 51, // low is back at its own priority
        ]
    );
}
