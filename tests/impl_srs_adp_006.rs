//! Host checks written from the text of SRS-ADP-006.
//!
//! @relation(SRS-ADP-006)

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use oxide_rtos::{
    pdPASS, pdTRUE, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler, xEventGroupCreateStatic,
    xEventGroupSetBits, xEventGroupWaitBits, xPortGetFreeHeapSize, xQueueCreateStatic, xQueueReceive, xQueueSend,
    xTaskCreateStatic, xTimerCreateStatic, xTimerStart, StackType_t, StaticEventGroup_t, StaticQueue_t, StaticTask_t,
    StaticTimer_t, TimerHandle_t, MALLOC_FAIL_HITS,
};

static FREE_AT_START: AtomicUsize = AtomicUsize::new(0);
static FREE_AT_END: AtomicUsize = AtomicUsize::new(usize::MAX);
static FIRED: AtomicU32 = AtomicU32::new(0);
static OK: AtomicU32 = AtomicU32::new(0);

extern "C" fn on_timer(_timer: TimerHandle_t) {
    FIRED.fetch_add(1, Ordering::SeqCst);
}

extern "C" fn app(_arg: *mut c_void) {
    FREE_AT_START.store(xPortGetFreeHeapSize(), Ordering::SeqCst);
    let mut qbuf = [0u8; 4 * 4];
    let mut qobj: StaticQueue_t = unsafe { core::mem::zeroed() };
    let queue = xQueueCreateStatic(4, 4, qbuf.as_mut_ptr(), &mut qobj);
    let mut gobj: StaticEventGroup_t = unsafe { core::mem::zeroed() };
    let group = xEventGroupCreateStatic(&mut gobj);
    let mut tobj: StaticTimer_t = unsafe { core::mem::zeroed() };
    let timer = xTimerCreateStatic(c"t".as_ptr(), 2, 0, core::ptr::null_mut(), Some(on_timer), &mut tobj);
    let mut ok = 0;
    if !queue.is_null() && !group.is_null() && !timer.is_null() {
        let item = 7u32;
        let mut out = 0u32;
        ok += (xQueueSend(queue, (&item as *const u32).cast(), 0) == pdPASS) as u32;
        ok += (xQueueReceive(queue, (&mut out as *mut u32).cast(), 0) == pdPASS && out == 7) as u32;
        xEventGroupSetBits(group, 1);
        ok += (xEventGroupWaitBits(group, 1, pdTRUE, pdTRUE, 0) & 1) as u32;
        ok += (xTimerStart(timer, 0) == pdPASS) as u32;
        vTaskDelay(10);
    }
    OK.store(ok, Ordering::SeqCst);
    FREE_AT_END.store(xPortGetFreeHeapSize(), Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn kernel_services_after_start_do_not_use_the_heap() {
    let _guard = test_lock();
    let hits = MALLOC_FAIL_HITS.load(Ordering::SeqCst);
    let mut tcb: StaticTask_t = unsafe { core::mem::zeroed() };
    let mut stack = [0 as StackType_t; 2048];
    let task = xTaskCreateStatic(
        Some(app),
        c"ap".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        stack.as_mut_ptr(),
        &mut tcb,
    );
    assert!(!task.is_null());
    let before = xPortGetFreeHeapSize();
    vTaskStartScheduler();
    assert_eq!(OK.load(Ordering::SeqCst), 4);
    assert_eq!(FIRED.load(Ordering::SeqCst), 1);
    assert_eq!(FREE_AT_START.load(Ordering::SeqCst), before);
    assert_eq!(FREE_AT_END.load(Ordering::SeqCst), before);
    assert_eq!(MALLOC_FAIL_HITS.load(Ordering::SeqCst), hits);
}
