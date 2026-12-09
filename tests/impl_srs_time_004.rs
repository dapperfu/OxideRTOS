//! Host checks written from the text of SRS-TIME-004.
//!
//! @relation(SRS-TIME-004)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, set_preemption, set_time_slicing, taskYIELD, test_lock, vTaskEndScheduler, vTaskStartScheduler,
    xPortSysTickHandler, xTaskCreate,
};

static TURNS: AtomicU32 = AtomicU32::new(0);

fn note(id: u32) {
    TURNS.store(TURNS.load(Ordering::SeqCst) * 10 + id, Ordering::SeqCst);
}

extern "C" fn first(_arg: *mut c_void) {
    for _ in 0..3 {
        note(1);
        xPortSysTickHandler();
    }
    taskYIELD();
    note(1);
    vTaskEndScheduler();
}

extern "C" fn second(_arg: *mut c_void) {
    note(2);
    vTaskEndScheduler();
}

#[test]
fn equal_priority_task_keeps_running_across_ticks_until_it_yields() {
    let _guard = test_lock();
    set_preemption(true);
    set_time_slicing(false);
    TURNS.store(0, Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(first),
            c"a".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    assert_eq!(
        xTaskCreate(
            Some(second),
            c"b".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    set_time_slicing(true);
    assert_eq!(TURNS.load(Ordering::SeqCst), 1112);
}
