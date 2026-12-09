//! Host SMP model tests.
//!
//! @relation(SRS-MC-002)
//! @relation(LLR-MC-002-03)
//! @relation(STD-MC-002)
//! @relation(STD-MC-007)

use oxide_rtos::*;
use std::os::raw::c_void;
use std::sync::atomic::{AtomicU32, Ordering};

static STAGE: AtomicU32 = AtomicU32::new(0);

extern "C" fn ender(_arg: *mut c_void) {
    STAGE.store(1, Ordering::SeqCst);
    let current = xTaskGetCurrentTaskHandle();
    let on0 = xTaskGetCurrentTaskHandleForCore(0);
    let on1 = xTaskGetCurrentTaskHandleForCore(1);
    if !current.is_null() && current == on0 && !on1.is_null() && on1 == current {
        STAGE.store(99, Ordering::SeqCst);
    } else {
        STAGE.store(2, Ordering::SeqCst);
    }
    vTaskEndScheduler();
}

#[test]
fn affinity_set_and_get_round_trip() {
    let _g = test_lock();
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(
            Some(ender),
            c"aff".as_ptr(),
            2048,
            core::ptr::null_mut(),
            2,
            &mut handle
        ),
        pdPASS
    );
    vTaskCoreAffinitySet(handle, 0b01);
    assert_eq!(vTaskCoreAffinityGet(handle), 0b01);
}

#[test]
fn dual_run_prevention_on_selection() {
    let _g = test_lock();
    STAGE.store(0, Ordering::SeqCst);
    assert_eq!(oxideSetCoreId(0), pdTRUE);
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreateAffinitySet(
            Some(ender),
            c"dual".as_ptr(),
            2048,
            core::ptr::null_mut(),
            3,
            0b11,
            &mut handle
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(STAGE.load(Ordering::SeqCst), 2);
}

#[test]
fn multicore_critical_section_bounded() {
    let _g = test_lock();
    assert_eq!(oxideEnterMulticoreCritical(), pdPASS);
    assert_eq!(oxideExitMulticoreCritical(), pdPASS);
}

#[test]
fn ipi_request_and_take() {
    let _g = test_lock();
    assert_eq!(oxideSetCoreId(0), pdTRUE);
    if configNUMBER_OF_CORES > 1 {
        assert_eq!(oxideRequestCoreReschedule(1), pdPASS);
        assert_eq!(oxideSetCoreId(1), pdTRUE);
        assert_eq!(oxideTakeCoreReschedule(1), pdTRUE);
        assert_eq!(oxideTakeCoreReschedule(1), pdFALSE);
        assert_eq!(oxideSetCoreId(0), pdTRUE);
    } else {
        assert_eq!(oxideRequestCoreReschedule(0), pdPASS);
        assert_eq!(oxideTakeCoreReschedule(0), pdTRUE);
    }
}
