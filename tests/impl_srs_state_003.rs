//! Host checks written from the text of SRS-STATE-003.
//!
//! @relation(SRS-STATE-003)

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::*;

/// Bit per blocking service that blocked, did not assert, or returned a success code from interrupt context.
static BAD: AtomicU32 = AtomicU32::new(u32::MAX);
static TASK_WAIT: AtomicU32 = AtomicU32::new(0);

fn asserts() -> u32 {
    ASSERT_HITS.load(Ordering::SeqCst)
}

/// Run `call` inside a simulated interrupt. It must return at the same tick and run the assertion hook once.
fn from_isr(bit: u32, bad: &mut u32, call: impl FnOnce() -> bool) {
    let tick = xTaskGetTickCount();
    let before = asserts();
    vPortSimulateInterruptEnter();
    let failed = call();
    vPortSimulateInterruptExit();
    if !failed || asserts() != before + 1 || xTaskGetTickCount() != tick {
        *bad |= 1 << bit;
    }
}

static MUTEX: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

/// Take the mutex so it is held when the interrupt asks for it, then wait forever.
extern "C" fn mutex_holder(_arg: *mut c_void) {
    let _ = xSemaphoreTake(MUTEX.load(Ordering::SeqCst) as SemaphoreHandle_t, 0);
    vTaskDelay(portMAX_DELAY);
}

extern "C" fn body(_arg: *mut c_void) {
    let queue = xQueueCreate(1, 4);
    let sem = xSemaphoreCreateBinary();
    let group = xEventGroupCreate();
    let stream = xStreamBufferCreate(16, 1);
    let mut bad = 0u32;
    let mut out = 0u32;
    let mut bytes = [0u8; 4];
    let item = 1u32;
    xQueueSend(queue, &item as *const u32 as *const c_void, 0);
    let _ = xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, 0);
    from_isr(0, &mut bad, || {
        xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, 5) != pdPASS
    });
    from_isr(1, &mut bad, || {
        xQueuePeek(queue, &mut out as *mut u32 as *mut c_void, 5) != pdPASS
    });
    xQueueSend(queue, &item as *const u32 as *const c_void, 0);
    from_isr(2, &mut bad, || {
        xQueueSend(queue, &item as *const u32 as *const c_void, 5) != pdPASS
    });
    from_isr(3, &mut bad, || xSemaphoreTake(sem, 5) != pdPASS);
    from_isr(4, &mut bad, || {
        xEventGroupWaitBits(group, 1, pdTRUE, pdFALSE, 5) & 1 == 0
    });
    from_isr(5, &mut bad, || xTaskNotifyWait(0, 0, &mut out, 5) != pdPASS);
    from_isr(6, &mut bad, || ulTaskNotifyTake(pdTRUE, 5) == 0);
    from_isr(7, &mut bad, || {
        xStreamBufferReceive(stream, bytes.as_mut_ptr().cast(), 4, 5) == 0
    });
    from_isr(8, &mut bad, || {
        vTaskDelay(5);
        true
    });
    let full = [0u8; 16];
    xStreamBufferSend(stream, full.as_ptr().cast(), 16, 0);
    from_isr(9, &mut bad, || {
        xStreamBufferSend(stream, bytes.as_ptr().cast(), 4, 5) == 0
    });
    let message = xMessageBufferCreate(16);
    from_isr(10, &mut bad, || {
        xMessageBufferReceive(message, bytes.as_mut_ptr().cast(), 4, 5) == 0
    });
    from_isr(12, &mut bad, || xEventGroupSync(group, 0, 2, 5) & 2 == 0);
    let mutex = xSemaphoreCreateMutex();
    MUTEX.store(mutex, Ordering::SeqCst);
    // The higher-priority holder runs at once, takes the mutex, and waits.
    let _ = xTaskCreate(
        Some(mutex_holder),
        c"mh".as_ptr(),
        2048,
        core::ptr::null_mut(),
        2,
        core::ptr::null_mut(),
    );
    from_isr(11, &mut bad, || xSemaphoreTake(mutex, 5) != pdPASS);
    from_isr(13, &mut bad, || {
        let mut previous = xTaskGetTickCount();
        xTaskDelayUntil(&mut previous, 5) == pdFALSE
    });
    // The same queue receive from the task blocks for the 5-tick timeout.
    let _ = xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, 0);
    let tick = xTaskGetTickCount();
    let code = xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, 5);
    TASK_WAIT.store(
        if code == errQUEUE_EMPTY {
            xTaskGetTickCount() - tick
        } else {
            0
        },
        Ordering::SeqCst,
    );
    BAD.store(bad, Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn blocking_services_assert_from_interrupt_context_and_block_from_a_task() {
    let _guard = test_lock();
    BAD.store(u32::MAX, Ordering::SeqCst);
    let code = xTaskCreate(
        Some(body),
        c"s3".as_ptr(),
        8192,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(BAD.load(Ordering::SeqCst), 0, "bitmask of services that misbehaved");
    assert_eq!(TASK_WAIT.load(Ordering::SeqCst), 5);
}
