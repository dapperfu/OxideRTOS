//! Host checks written from the text of SRS-STATE-007.
//!
//! @relation(SRS-STATE-007)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::*;

const WAIT: u32 = 8;

/// Bit per service whose wait did not last 8 ticks or did not return the reference timeout result.
static BAD: AtomicU32 = AtomicU32::new(u32::MAX);

/// Run `call` from the task. It must return the timeout result after exactly `WAIT` ticks.
fn timed(bit: u32, bad: &mut u32, call: impl FnOnce() -> bool) {
    let tick = xTaskGetTickCount();
    let timed_out = call();
    if !timed_out || xTaskGetTickCount().wrapping_sub(tick) != WAIT {
        *bad |= 1 << bit;
    }
}

extern "C" fn body(_arg: *mut c_void) {
    let queue = xQueueCreate(1, 4);
    let sem = xSemaphoreCreateBinary();
    let group = xEventGroupCreate();
    let stream = xStreamBufferCreate(8, 1);
    let message = xMessageBufferCreate(16);
    let mut out = 0u32;
    let mut bytes = [0u8; 8];
    let item = 1u32;
    let mut bad = 0u32;
    timed(0, &mut bad, || {
        xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, WAIT) == errQUEUE_EMPTY
    });
    timed(1, &mut bad, || {
        xQueuePeek(queue, &mut out as *mut u32 as *mut c_void, WAIT) == errQUEUE_EMPTY
    });
    let _ = xQueueSend(queue, &item as *const u32 as *const c_void, 0);
    timed(2, &mut bad, || {
        xQueueSend(queue, &item as *const u32 as *const c_void, WAIT) == errQUEUE_FULL
    });
    timed(3, &mut bad, || xSemaphoreTake(sem, WAIT) == pdFAIL);
    timed(4, &mut bad, || {
        xEventGroupWaitBits(group, 1, pdTRUE, pdFALSE, WAIT) & 1 == 0
    });
    timed(5, &mut bad, || xTaskNotifyWait(0, 0, &mut out, WAIT) == pdFAIL);
    timed(6, &mut bad, || ulTaskNotifyTake(pdTRUE, WAIT) == 0);
    timed(7, &mut bad, || {
        xStreamBufferReceive(stream, bytes.as_mut_ptr().cast(), 8, WAIT) == 0
    });
    let _ = xStreamBufferSend(stream, bytes.as_ptr().cast(), 8, 0);
    timed(8, &mut bad, || {
        xStreamBufferSend(stream, bytes.as_ptr().cast(), 1, WAIT) == 0
    });
    timed(9, &mut bad, || {
        xMessageBufferReceive(message, bytes.as_mut_ptr().cast(), 8, WAIT) == 0
    });
    timed(10, &mut bad, || xEventGroupSync(group, 0, 2, WAIT) & 2 == 0);
    BAD.store(bad, Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn each_blocking_wait_ends_after_the_supplied_ticks_with_the_timeout_result() {
    let _guard = test_lock();
    BAD.store(u32::MAX, Ordering::SeqCst);
    let code = xTaskCreate(
        Some(body),
        c"s7".as_ptr(),
        8192,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(BAD.load(Ordering::SeqCst), 0, "bitmask of services that misbehaved");
}

static AFTER_DELAY: AtomicU32 = AtomicU32::new(u32::MAX);

extern "C" fn waits_after_delays(_arg: *mut c_void) {
    let queue = xQueueCreate(1, 4);
    let sem = xSemaphoreCreateBinary();
    let group = xEventGroupCreate();
    let stream = xStreamBufferCreate(8, 1);
    let mut out = 0u32;
    let mut bytes = [0u8; 8];
    let mut bad = 0u32;
    vTaskDelay(1);
    timed(0, &mut bad, || {
        xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, WAIT) == errQUEUE_EMPTY
    });
    vTaskDelay(1);
    timed(1, &mut bad, || xSemaphoreTake(sem, WAIT) == pdFAIL);
    let mut previous = xTaskGetTickCount();
    let _ = xTaskDelayUntil(&mut previous, 1);
    timed(2, &mut bad, || {
        xEventGroupWaitBits(group, 1, pdTRUE, pdFALSE, WAIT) & 1 == 0
    });
    vTaskDelay(1);
    timed(3, &mut bad, || xTaskNotifyWait(0, 0, &mut out, WAIT) == pdFAIL);
    vTaskDelay(1);
    timed(4, &mut bad, || {
        xStreamBufferReceive(stream, bytes.as_mut_ptr().cast(), 8, WAIT) == 0
    });
    AFTER_DELAY.store(bad, Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn a_wait_after_a_finished_delay_still_lasts_the_supplied_ticks() {
    let _guard = test_lock();
    AFTER_DELAY.store(u32::MAX, Ordering::SeqCst);
    let code = xTaskCreate(
        Some(waits_after_delays),
        c"s7d".as_ptr(),
        8192,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(
        AFTER_DELAY.load(Ordering::SeqCst),
        0,
        "bitmask of services that misbehaved"
    );
}

static ABORTED_WAIT: AtomicU32 = AtomicU32::new(0);

extern "C" fn delayed_then_waits(_arg: *mut c_void) {
    vTaskDelay(portMAX_DELAY);
    let queue = xQueueCreate(1, 4);
    let mut out = 0u32;
    let tick = xTaskGetTickCount();
    let code = xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, WAIT);
    ABORTED_WAIT.store(
        if code == errQUEUE_EMPTY {
            xTaskGetTickCount() - tick
        } else {
            0
        },
        Ordering::SeqCst,
    );
    vTaskEndScheduler();
}

extern "C" fn aborter(arg: *mut c_void) {
    let _ = xTaskAbortDelay(arg as TaskHandle_t);
    vTaskDelay(portMAX_DELAY);
}

#[test]
fn a_wait_after_an_aborted_delay_still_lasts_the_supplied_ticks() {
    let _guard = test_lock();
    ABORTED_WAIT.store(0, Ordering::SeqCst);
    let mut waiter: TaskHandle_t = core::ptr::null_mut();
    let code = xTaskCreate(
        Some(delayed_then_waits),
        c"w".as_ptr(),
        4096,
        core::ptr::null_mut(),
        2,
        &mut waiter,
    );
    assert_eq!(code, pdPASS);
    let code = xTaskCreate(Some(aborter), c"a".as_ptr(), 2048, waiter, 1, core::ptr::null_mut());
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(ABORTED_WAIT.load(Ordering::SeqCst), WAIT);
}
