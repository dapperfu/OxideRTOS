//! Host checks written from the text of SRS-TIME-003.
//!
//! @relation(SRS-TIME-003)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, set_preemption, set_time_slicing, test_lock, vTaskEndScheduler, vTaskStartScheduler, xPortSysTickHandler,
    xTaskCreate,
};

/// Task id of each turn, one decimal digit per turn.
static TURNS: AtomicU32 = AtomicU32::new(0);
static COUNT: AtomicU32 = AtomicU32::new(0);

extern "C" fn turn_taker(arg: *mut c_void) {
    let id = arg as usize as u32;
    loop {
        if COUNT.fetch_add(1, Ordering::SeqCst) >= 6 {
            vTaskEndScheduler();
        }
        TURNS.store(TURNS.load(Ordering::SeqCst) * 10 + id, Ordering::SeqCst);
        xPortSysTickHandler();
    }
}

#[test]
fn equal_priority_ready_tasks_rotate_at_each_tick() {
    let _guard = test_lock();
    set_preemption(true);
    set_time_slicing(true);
    TURNS.store(0, Ordering::SeqCst);
    COUNT.store(0, Ordering::SeqCst);
    for id in [1usize, 2] {
        let code = xTaskCreate(
            Some(turn_taker),
            c"slice".as_ptr(),
            2048,
            id as *mut c_void,
            1,
            core::ptr::null_mut(),
        );
        assert_eq!(code, pdPASS);
    }
    vTaskStartScheduler();
    assert_eq!(TURNS.load(Ordering::SeqCst), 121212);
}
