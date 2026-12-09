//! Host checks written from the text of SRS-STATE-005.
//!
//! @relation(SRS-STATE-005)

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, portMAX_DELAY, set_preemption, test_lock, vTaskEndScheduler, vTaskStartScheduler, vTaskSuspendAll,
    xPortSysTickHandler, xSemaphoreCreateBinary, xSemaphoreGive, xSemaphoreTake, xTaskCreate, xTaskResumeAll,
    SemaphoreHandle_t,
};

static ORDER: AtomicU32 = AtomicU32::new(0);
static SEM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

fn note(step: u32) {
    let order = ORDER.load(Ordering::SeqCst);
    ORDER.store(order * 10 + step, Ordering::SeqCst);
}

extern "C" fn high(_arg: *mut c_void) {
    let _ = xSemaphoreTake(SEM.load(Ordering::SeqCst) as SemaphoreHandle_t, portMAX_DELAY);
    note(3);
    vTaskEndScheduler();
}

extern "C" fn low(_arg: *mut c_void) {
    vTaskSuspendAll();
    note(1);
    let _ = xSemaphoreGive(SEM.load(Ordering::SeqCst) as SemaphoreHandle_t);
    xPortSysTickHandler();
    note(2);
    let _ = xTaskResumeAll();
    note(4);
    vTaskEndScheduler();
}

#[test]
fn readied_higher_task_waits_until_the_scheduler_resumes() {
    let _guard = test_lock();
    set_preemption(true);
    ORDER.store(0, Ordering::SeqCst);
    SEM.store(xSemaphoreCreateBinary(), Ordering::SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(high),
            c"hi".as_ptr(),
            2048,
            core::ptr::null_mut(),
            3,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    assert_eq!(
        xTaskCreate(
            Some(low),
            c"lo".as_ptr(),
            2048,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    // The give and a tick inside the suspended region do not switch. The switch comes at xTaskResumeAll.
    assert_eq!(ORDER.load(Ordering::SeqCst), 123);
}
