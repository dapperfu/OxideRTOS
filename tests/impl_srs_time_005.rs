//! Host checks written from the text of SRS-TIME-005.
//!
//! The host cannot time the preemption. It counts the selection steps the
//! scheduler uses to switch to the readied task at 2 and 32 tasks. The latency
//! capture in STD-TIME-005 needs the target.
//!
//! @relation(SRS-TIME-005)

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use oxide_rtos::{
    pdPASS, pick_steps, portMAX_DELAY, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler,
    xSemaphoreCreateBinary, xSemaphoreGive, xSemaphoreTake, xTaskCreate,
};

static SEM: AtomicUsize = AtomicUsize::new(0);
static HIGH_RAN: AtomicBool = AtomicBool::new(false);
static RAN_BEFORE_GIVE_RETURNED: AtomicBool = AtomicBool::new(false);
static STEPS: AtomicU32 = AtomicU32::new(u32::MAX);

extern "C" fn high(_arg: *mut c_void) {
    xSemaphoreTake(SEM.load(Ordering::SeqCst) as _, portMAX_DELAY);
    STEPS.store(pick_steps(), Ordering::SeqCst);
    HIGH_RAN.store(true, Ordering::SeqCst);
    vTaskDelay(1_000_000);
}

extern "C" fn filler(_arg: *mut c_void) {
    vTaskDelay(1_000_000);
}

extern "C" fn low(_arg: *mut c_void) {
    xSemaphoreGive(SEM.load(Ordering::SeqCst) as _);
    RAN_BEFORE_GIVE_RETURNED.store(HIGH_RAN.load(Ordering::SeqCst), Ordering::SeqCst);
    vTaskEndScheduler();
}

fn run(tasks: usize) -> u32 {
    let _guard = test_lock();
    oxide_rtos::set_preemption(true);
    HIGH_RAN.store(false, Ordering::SeqCst);
    RAN_BEFORE_GIVE_RETURNED.store(false, Ordering::SeqCst);
    STEPS.store(u32::MAX, Ordering::SeqCst);
    let sem = xSemaphoreCreateBinary();
    assert!(!sem.is_null());
    SEM.store(sem as usize, Ordering::SeqCst);
    for _ in 0..tasks - 2 {
        assert_eq!(
            xTaskCreate(
                Some(filler),
                c"f".as_ptr(),
                256,
                core::ptr::null_mut(),
                2,
                core::ptr::null_mut()
            ),
            pdPASS
        );
    }
    assert_eq!(
        xTaskCreate(
            Some(high),
            c"hi".as_ptr(),
            2048,
            core::ptr::null_mut(),
            4,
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
    assert!(RAN_BEFORE_GIVE_RETURNED.load(Ordering::SeqCst));
    STEPS.load(Ordering::SeqCst)
}

#[test]
fn preemption_after_a_give_uses_the_same_steps_at_2_and_32_tasks() {
    let small = run(2);
    let large = run(32);
    assert_eq!(small, 1);
    assert_eq!(large, small);
}
