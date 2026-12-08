//! Host verification for LLR-TASK-011-02, written from the requirement text and STD-TASK-011-02.
//!
//! @relation(LLR-TASK-011-02)
//!
//! LLR-TASK-011-02: The OxideRTOS CSCI shall return the task name from pcTaskGetName with the meaning
//! the FreeRTOS Kernel V11.3.3 reference gives that name.

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, Ordering::SeqCst};
use oxide_rtos::config::configMAX_TASK_NAME_LEN;
use oxide_rtos::*;

static ARM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static NAMES: std::sync::Mutex<Vec<Vec<u8>>> = std::sync::Mutex::new(Vec::new());

fn read(name: *const core::ffi::c_char) -> Vec<u8> {
    assert!(!name.is_null());
    unsafe { CStr::from_ptr(name) }.to_bytes().to_vec()
}

extern "C" fn quiet(_arg: *mut c_void) {
    vTaskDelay(portMAX_DELAY);
}

extern "C" fn caller(_arg: *mut c_void) {
    let mut names = NAMES.lock().unwrap();
    names.push(read(pcTaskGetName(ARM.load(SeqCst))));
    names.push(read(pcTaskGetName(core::ptr::null_mut())));
    drop(names);
    vTaskEndScheduler();
}

#[test]
fn handle_query_and_null_query_return_the_task_names() {
    let _guard = test_lock();
    NAMES.lock().unwrap().clear();
    let mut arm: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(Some(quiet), c"arm".as_ptr(), 512, core::ptr::null_mut(), 1, &mut arm),
        pdPASS
    );
    ARM.store(arm, SeqCst);
    assert_eq!(
        xTaskCreate(
            Some(caller),
            c"caller".as_ptr(),
            1024,
            core::ptr::null_mut(),
            2,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    let names = NAMES.lock().unwrap().clone();
    assert_eq!(names, vec![b"arm".to_vec(), b"caller".to_vec()]);
}

#[test]
fn long_name_is_cut_to_the_configured_length() {
    let _guard = test_lock();
    let long = c"abcdefghijklmnopqrstuvwxyz";
    let mut task: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(Some(quiet), long.as_ptr(), 512, core::ptr::null_mut(), 1, &mut task),
        pdPASS
    );
    let name = read(pcTaskGetName(task));
    assert_eq!(name, long.to_bytes()[..configMAX_TASK_NAME_LEN - 1].to_vec());
}
