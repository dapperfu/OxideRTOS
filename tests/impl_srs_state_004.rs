//! Host checks written from the text of SRS-STATE-004.
//!
//! @relation(SRS-STATE-004)

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::*;

static ORDER: AtomicU32 = AtomicU32::new(0);
static WOKEN: AtomicU32 = AtomicU32::new(0);
static BAD: AtomicU32 = AtomicU32::new(u32::MAX);
static SEM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

fn note(step: u32) {
    let order = ORDER.load(Ordering::SeqCst);
    ORDER.store(order * 10 + step, Ordering::SeqCst);
}

fn asserts() -> u32 {
    ASSERT_HITS.load(Ordering::SeqCst)
}

extern "C" fn high(_arg: *mut c_void) {
    let _ = xSemaphoreTake(SEM.load(Ordering::SeqCst) as SemaphoreHandle_t, portMAX_DELAY);
    note(3);
    vTaskEndScheduler();
}

extern "C" fn low(_arg: *mut c_void) {
    let sem = SEM.load(Ordering::SeqCst) as SemaphoreHandle_t;
    let mut woken: BaseType_t = pdFALSE;
    let tick = xTaskGetTickCount();
    let before = asserts();
    vPortSimulateInterruptEnter();
    let code = xSemaphoreGiveFromISR(sem, &mut woken);
    note(1);
    WOKEN.store(woken as u32, Ordering::SeqCst);
    if code != pdPASS || asserts() != before || xTaskGetTickCount() != tick {
        BAD.store(1, Ordering::SeqCst);
    }
    vPortSimulateInterruptExit();
    note(2);
    vTaskEndScheduler();
}

#[test]
fn from_isr_give_does_not_block_sets_the_woken_flag_and_the_higher_task_runs_after_the_interrupt() {
    let _guard = test_lock();
    set_preemption(true);
    ORDER.store(0, Ordering::SeqCst);
    BAD.store(0, Ordering::SeqCst);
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
    assert_eq!(BAD.load(Ordering::SeqCst), 0);
    assert_eq!(WOKEN.load(Ordering::SeqCst), pdTRUE as u32);
    // The give returns inside the interrupt. The higher task runs at the interrupt exit, before the low task resumes.
    assert_eq!(ORDER.load(Ordering::SeqCst), 13);
}

extern "C" fn parked(_arg: *mut c_void) {}

/// Every FromISR service called outside Interrupt Context runs the assertion hook before it returns.
#[test]
fn from_isr_services_assert_outside_interrupt_context() {
    let _guard = test_lock();
    let mut task: TaskHandle_t = core::ptr::null_mut();
    assert_eq!(
        xTaskCreate(Some(parked), c"p".as_ptr(), 256, core::ptr::null_mut(), 1, &mut task),
        pdPASS
    );
    let queue = xQueueCreate(2, 4);
    let sem = xSemaphoreCreateBinary();
    let group = xEventGroupCreate();
    let stream = xStreamBufferCreate(16, 1);
    let item = 1u32;
    let mut out = 0u32;
    let mut woken: BaseType_t = pdFALSE;
    let mut bytes = [0u8; 4];
    let mut failed = Vec::new();
    let mut expect = |name: &str, call: &mut dyn FnMut()| {
        let before = asserts();
        call();
        if asserts() != before + 1 {
            failed.push(name.to_owned());
        }
    };
    expect("xQueueGenericSendFromISR", &mut || {
        let _ = xQueueGenericSendFromISR(
            queue,
            &item as *const u32 as *const c_void,
            &mut woken,
            queueSEND_TO_BACK,
        );
    });
    expect("xQueueReceiveFromISR", &mut || {
        let _ = xQueueReceiveFromISR(queue, &mut out as *mut u32 as *mut c_void, &mut woken);
    });
    expect("xSemaphoreGiveFromISR", &mut || {
        let _ = xSemaphoreGiveFromISR(sem, &mut woken);
    });
    expect("xEventGroupSetBitsFromISR", &mut || {
        let _ = xEventGroupSetBitsFromISR(group, 1, &mut woken);
    });
    expect("xTaskGenericNotifyFromISR", &mut || {
        let _ = xTaskGenericNotifyFromISR(task, 0, 1, eNotifyAction::eSetBits, core::ptr::null_mut(), &mut woken);
    });
    expect("vTaskNotifyGiveFromISR", &mut || {
        vTaskNotifyGiveFromISR(task, &mut woken)
    });
    expect("xStreamBufferSendFromISR", &mut || {
        let _ = xStreamBufferSendFromISR(stream, bytes.as_ptr().cast(), 4, &mut woken);
    });
    expect("xStreamBufferReceiveFromISR", &mut || {
        let _ = xStreamBufferReceiveFromISR(stream, bytes.as_mut_ptr().cast(), 4, &mut woken);
    });
    expect("xTaskResumeFromISR", &mut || {
        let _ = xTaskResumeFromISR(task, &mut woken);
    });
    expect("uxTaskPriorityGetFromISR", &mut || {
        let _ = uxTaskPriorityGetFromISR(task);
    });
    expect("xTaskGetTickCountFromISR", &mut || {
        let _ = xTaskGetTickCountFromISR();
    });
    assert!(failed.is_empty(), "no assertion from {failed:?}");
}
