//! Host checks for semaphore, mutex, queue-ISR, timer, and suspend-all paths.
//!
//! @relation(SRS-SEM-001)
//! @relation(SRS-SEM-002)
//! @relation(SRS-QUEUE-003)
//! @relation(SRS-TMR-002)
//! @relation(SRS-TASK-005)

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    pdFALSE, pdPASS, portMAX_DELAY, test_lock, vPortSimulateInterruptEnter, vPortSimulateInterruptExit, vTaskDelay,
    vTaskEndScheduler, vTaskStartScheduler, vTaskSuspendAll, xQueueCreate, xQueueReceiveFromISR, xQueueSend,
    xSemaphoreCreateBinary, xSemaphoreCreateCounting, xSemaphoreCreateMutex, xSemaphoreCreateRecursiveMutex,
    xSemaphoreGive, xSemaphoreGiveFromISR, xSemaphoreGiveRecursive, xSemaphoreTake, xSemaphoreTakeRecursive,
    xTaskCreate, xTaskResumeAll, xTimerCreate, xTimerStart, xTimerStop, QueueHandle_t, SemaphoreHandle_t,
    TimerHandle_t,
};

fn name(text: &CStr) -> *const i8 {
    text.as_ptr()
}

static MARK: AtomicU32 = AtomicU32::new(0);
static SEM: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static QUEUE: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

extern "C" fn sem_taker(_arg: *mut c_void) {
    let sem = SEM.load(Ordering::SeqCst) as SemaphoreHandle_t;
    let code = xSemaphoreTake(sem, portMAX_DELAY);
    if code == pdPASS {
        MARK.store(1, Ordering::SeqCst);
    }
    vTaskEndScheduler();
}

extern "C" fn sem_giver(_arg: *mut c_void) {
    let sem = SEM.load(Ordering::SeqCst) as SemaphoreHandle_t;
    let _ = xSemaphoreGive(sem);
}

extern "C" fn counting_worker(_arg: *mut c_void) {
    let sem = SEM.load(Ordering::SeqCst) as SemaphoreHandle_t;
    assert_eq!(xSemaphoreTake(sem, 0), pdPASS);
    assert_eq!(xSemaphoreTake(sem, 0), pdPASS);
    assert_eq!(xSemaphoreTake(sem, 0), pdFALSE);
    MARK.store(2, Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn mutex_worker(_arg: *mut c_void) {
    let sem = SEM.load(Ordering::SeqCst) as SemaphoreHandle_t;
    assert_eq!(xSemaphoreTake(sem, 0), pdPASS);
    assert_eq!(xSemaphoreGive(sem), pdPASS);
    MARK.store(3, Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn recursive_worker(_arg: *mut c_void) {
    let sem = SEM.load(Ordering::SeqCst) as SemaphoreHandle_t;
    assert_eq!(xSemaphoreTakeRecursive(sem, 0), pdPASS);
    assert_eq!(xSemaphoreTakeRecursive(sem, 0), pdPASS);
    assert_eq!(xSemaphoreGiveRecursive(sem), pdPASS);
    assert_eq!(xSemaphoreGiveRecursive(sem), pdPASS);
    MARK.store(4, Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn isr_receiver(_arg: *mut c_void) {
    let queue = QUEUE.load(Ordering::SeqCst) as QueueHandle_t;
    let mut out = 0u32;
    let mut woken = pdFALSE;
    vPortSimulateInterruptEnter();
    let code = xQueueReceiveFromISR(queue, &mut out as *mut u32 as *mut c_void, &mut woken);
    vPortSimulateInterruptExit();
    if code == pdPASS {
        MARK.store(out, Ordering::SeqCst);
    }
    vTaskEndScheduler();
}

extern "C" fn isr_sender(_arg: *mut c_void) {
    let queue = QUEUE.load(Ordering::SeqCst) as QueueHandle_t;
    let item = 77u32;
    let _ = xQueueSend(queue, &item as *const u32 as *const c_void, 0);
}

extern "C" fn timer_cb(_timer: TimerHandle_t) {
    MARK.fetch_add(1, Ordering::SeqCst);
}

extern "C" fn timer_stop_watcher(_arg: *mut c_void) {
    let timer = SEM.load(Ordering::SeqCst) as TimerHandle_t;
    assert_eq!(xTimerStop(timer, 0), pdPASS);
    vTaskDelay(4);
    vTaskEndScheduler();
}

extern "C" fn suspend_all_worker(_arg: *mut c_void) {
    vTaskSuspendAll();
    MARK.store(1, Ordering::SeqCst);
    let _ = xTaskResumeAll();
    MARK.store(2, Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn isr_give_worker(_arg: *mut c_void) {
    let sem = SEM.load(Ordering::SeqCst) as SemaphoreHandle_t;
    let mut woken = pdFALSE;
    vPortSimulateInterruptEnter();
    let code = xSemaphoreGiveFromISR(sem, &mut woken);
    vPortSimulateInterruptExit();
    MARK.store(if code == pdPASS { 8 } else { 0 }, Ordering::SeqCst);
    vTaskEndScheduler();
}

fn spawn(entry: oxide_rtos::TaskFunction_t, label: &CStr, priority: u32) {
    let code = xTaskCreate(entry, name(label), 2048, core::ptr::null_mut(), priority, core::ptr::null_mut());
    assert_eq!(code, pdPASS);
}

#[test]
fn binary_semaphore_unblocks_a_waiter() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    let sem = xSemaphoreCreateBinary();
    assert!(!sem.is_null());
    SEM.store(sem, Ordering::SeqCst);
    spawn(Some(sem_taker), c"sem-take", 2);
    spawn(Some(sem_giver), c"sem-give", 1);
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 1);
}

#[test]
fn counting_semaphore_tracks_initial_count() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    let sem = xSemaphoreCreateCounting(3, 2);
    assert!(!sem.is_null());
    SEM.store(sem, Ordering::SeqCst);
    spawn(Some(counting_worker), c"count", 1);
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 2);
}

#[test]
fn mutex_take_and_give() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    let sem = xSemaphoreCreateMutex();
    assert!(!sem.is_null());
    SEM.store(sem, Ordering::SeqCst);
    spawn(Some(mutex_worker), c"mutex", 1);
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 3);
}

#[test]
fn recursive_mutex_nested_take_give() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    let sem = xSemaphoreCreateRecursiveMutex();
    assert!(!sem.is_null());
    SEM.store(sem, Ordering::SeqCst);
    spawn(Some(recursive_worker), c"rec", 1);
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 4);
}

#[test]
fn queue_receive_from_isr_reads_a_queued_item() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    let queue = xQueueCreate(1, 4);
    assert!(!queue.is_null());
    QUEUE.store(queue, Ordering::SeqCst);
    spawn(Some(isr_sender), c"isr-send", 2);
    spawn(Some(isr_receiver), c"isr-recv", 1);
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 77);
}

#[test]
fn stopped_one_shot_timer_does_not_run_callback() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    let timer = xTimerCreate(name(c"stop"), 2, pdFALSE, core::ptr::null_mut(), Some(timer_cb));
    assert!(!timer.is_null());
    assert_eq!(xTimerStart(timer, 0), pdPASS);
    SEM.store(timer, Ordering::SeqCst);
    spawn(Some(timer_stop_watcher), c"stop-watch", 1);
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 0);
}

#[test]
fn suspend_all_and_resume_all_return_to_task_context() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    spawn(Some(suspend_all_worker), c"susall", 1);
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 2);
}

#[test]
fn semaphore_give_from_isr_succeeds_on_empty_binary() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    let sem = xSemaphoreCreateBinary();
    assert!(!sem.is_null());
    SEM.store(sem, Ordering::SeqCst);
    spawn(Some(isr_give_worker), c"isr-give", 1);
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 8);
}
