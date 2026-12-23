//! SRS-TIME-011: tasks whose delays expire on the same tick become ready in the order they blocked.
//!
//! @relation(SRS-TIME-011)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{pdPASS, portMAX_DELAY, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate};

static ORDER: AtomicU32 = AtomicU32::new(0);
static SEEN: AtomicU32 = AtomicU32::new(0);

/// Append `id` (one hex digit) to ORDER; the third arrival ends the run.
fn arrive(id: u32) {
    ORDER.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |o| Some(o << 4 | id)).unwrap();
    if SEEN.fetch_add(1, Ordering::SeqCst) == 2 {
        vTaskEndScheduler();
    }
    vTaskDelay(portMAX_DELAY);
}

/// Blocks first, at tick 0, until tick 10.
extern "C" fn first(_: *mut c_void) {
    vTaskDelay(10);
    arrive(1);
}

/// Blocks second, at tick 4, until tick 10.
extern "C" fn second(_: *mut c_void) {
    vTaskDelay(4);
    vTaskDelay(6);
    arrive(2);
}

/// Blocks last, at tick 7, until tick 10.
extern "C" fn third(_: *mut c_void) {
    vTaskDelay(7);
    vTaskDelay(3);
    arrive(3);
}

/// Purpose: Three equal-priority tasks wake on tick 10 and must run in the order they blocked for it.
/// Rationale: Created in reverse, so creation order cannot stand in for blocking order.
/// Reference: Req: SRS-TIME-011, plans/20261223_125007_same-tick-wake-order-fifo.md
#[test]
fn same_tick_waiters_wake_in_blocking_order() {
    let _guard = test_lock();
    ORDER.store(0, Ordering::SeqCst);
    SEEN.store(0, Ordering::SeqCst);
    for (entry, label) in [(third as extern "C" fn(*mut c_void), c"third"), (second, c"second"), (first, c"first")] {
        let code = xTaskCreate(Some(entry), label.as_ptr(), 2048, core::ptr::null_mut(), 2, core::ptr::null_mut());
        assert_eq!(code, pdPASS);
    }
    vTaskStartScheduler();
    assert_eq!(ORDER.load(Ordering::SeqCst), 0x123);
}
