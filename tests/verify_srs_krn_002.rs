//! Host verification for SRS-KRN-002, written from the requirement text and STD-KRN-002.
//!
//! @relation(SRS-KRN-002)
//!
//! SRS-KRN-002: The OxideRTOS CSCI shall mask interrupts with taskDISABLE_INTERRUPTS and unmask them with
//! taskENABLE_INTERRUPTS, as the FreeRTOS Kernel V11.3.3 reference describes.
//!
//! The toggling GPIO interrupt of STD-KRN-002 is replaced by the tick interrupt. The rationale gives these
//! macros the non-nesting meaning, so one enable unmasks after two disables.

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

extern "C" fn masker(_arg: *mut c_void) {
    let hook0 = TICK_HITS.load(SeqCst);
    let tick0 = xTaskGetTickCount();
    let seen = || {
        note(xTaskGetTickCount() - tick0);
        note(TICK_HITS.load(SeqCst) - hook0);
    };
    taskDISABLE_INTERRUPTS();
    xPortSysTickHandler();
    xPortSysTickHandler();
    seen(); // the gap: no tick serviced
    taskENABLE_INTERRUPTS();
    seen(); // serviced on enable
    xPortSysTickHandler();
    seen(); // toggling again
    taskDISABLE_INTERRUPTS();
    taskDISABLE_INTERRUPTS();
    taskENABLE_INTERRUPTS();
    xPortSysTickHandler();
    seen(); // one enable unmasks: no nesting
    vTaskEndScheduler();
}

#[test]
fn disable_stops_the_tick_and_enable_resumes_it() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    spawn(masker, c"mask", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![0, 0, 2, 2, 3, 3, 4, 4]);
}

extern "C" fn high(_arg: *mut c_void) {
    note(100);
    vTaskEndScheduler();
}

extern "C" fn low_masked(_arg: *mut c_void) {
    taskDISABLE_INTERRUPTS();
    spawn(high, c"high", 3);
    note(1);
    taskENABLE_INTERRUPTS();
    note(9);
}

#[test]
fn no_switch_while_disabled() {
    let _guard = test_lock();
    LEN.store(0, SeqCst);
    spawn(low_masked, c"low", 1);
    vTaskStartScheduler();
    assert_eq!(notes(), vec![1, 100]);
}
