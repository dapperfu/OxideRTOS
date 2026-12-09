//! Host verification for SRS-KRN-001, written from the requirement text and STD-KRN-001.
//!
//! @relation(SRS-KRN-001)
//!
//! SRS-KRN-001: The OxideRTOS CSCI shall mask interrupts on taskENTER_CRITICAL and unmask them on the
//! matching taskEXIT_CRITICAL, nesting so that interrupts stay masked until the outermost exit.
//!
//! The toggling GPIO interrupt of STD-KRN-001 is replaced by the tick interrupt: while interrupts are
//! masked the tick is not serviced (no count change, no tick hook), and it is serviced once unmasked.
//! The host entry points for taskENTER_CRITICAL and taskEXIT_CRITICAL are vTaskEnterCritical and
//! vTaskExitCritical.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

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

extern "C" fn nested(_arg: *mut c_void) {
    let hook0 = TICK_HITS.load(SeqCst);
    let tick0 = xTaskGetTickCount();
    let seen = |log: &dyn Fn(u32)| {
        log(xTaskGetTickCount() - tick0);
        log(TICK_HITS.load(SeqCst) - hook0);
    };
    vTaskEnterCritical();
    xPortSysTickHandler();
    seen(&note); // masked after the first enter
    vTaskEnterCritical();
    vTaskExitCritical();
    xPortSysTickHandler();
    seen(&note); // still masked after the inner exit
    vTaskExitCritical();
    seen(&note); // serviced after the outer exit
    xPortSysTickHandler();
    seen(&note); // unmasked
    vTaskEndScheduler();
}

#[test]
fn interrupts_stay_masked_until_the_outermost_exit() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    spawn(nested, c"nested", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![0, 0, 0, 0, 2, 2, 3, 3]);
}

extern "C" fn high(_arg: *mut c_void) {
    note(100);
    vTaskEndScheduler();
}

extern "C" fn low_in_critical(_arg: *mut c_void) {
    vTaskEnterCritical();
    vTaskEnterCritical();
    // A higher-priority task becomes ready: no switch while masked.
    spawn(high, c"high", 3);
    note(1);
    vTaskExitCritical();
    note(2);
    vTaskExitCritical();
    note(9);
}

#[test]
fn a_switch_waits_for_the_outermost_exit() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    spawn(low_in_critical, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 2, 100]);
}
