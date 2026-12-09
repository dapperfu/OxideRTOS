//! Host checks written from the requirement text.
//!
//! @relation(SRS-TASK-005)

use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    eNotifyAction, eTaskState, pdFALSE, pdPASS, pdTRUE, portMAX_DELAY, set_preemption, taskSCHEDULER_NOT_STARTED,
    test_lock, uxTaskPriorityGet, vTaskDelay, vTaskDelete, vTaskEndScheduler, vTaskEnterCritical, vTaskExitCritical,
    vTaskPrioritySet, vTaskResume, vTaskStartScheduler, vTaskSuspend, xEventGroupCreate, xEventGroupSetBits,
    xEventGroupWaitBits, xPortSysTickHandler, xQueueCreate, xQueueReceive, xQueueSend, xTaskCreate, xTaskDelayUntil,
    xTaskGenericNotify, xTaskGetSchedulerState, xTaskGetTickCount, xTaskNotifyWait, xTimerCreate, xTimerStart,
    EventGroupHandle_t, QueueHandle_t, TaskHandle_t, TimerHandle_t,
};
use std::sync::atomic::AtomicBool;

fn name(text: &CStr) -> *const i8 {
    text.as_ptr()
}

static MARK: AtomicU32 = AtomicU32::new(0);
static QUEUE: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static GROUP: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static TIMER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static SAW_HIGH: AtomicBool = AtomicBool::new(false);

extern "C" fn delay_worker(_arg: *mut c_void) {
    vTaskDelay(3);
    MARK.store(xTaskGetTickCount(), Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn high_worker(_arg: *mut c_void) {
    SAW_HIGH.store(true, Ordering::SeqCst);
    MARK.store(2, Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn low_creates_high(_arg: *mut c_void) {
    let _ = xTaskCreate(
        Some(high_worker),
        name(c"high"),
        2048,
        core::ptr::null_mut(),
        2,
        core::ptr::null_mut(),
    );
    if !SAW_HIGH.load(Ordering::SeqCst) {
        MARK.store(1, Ordering::SeqCst);
    }
    vTaskEndScheduler();
}

extern "C" fn crit_low(_arg: *mut c_void) {
    vTaskEnterCritical();
    let _ = xTaskCreate(
        Some(crit_high),
        name(c"crit-high"),
        2048,
        core::ptr::null_mut(),
        3,
        core::ptr::null_mut(),
    );
    MARK.store(1, Ordering::SeqCst);
    vTaskExitCritical();
}

extern "C" fn crit_high(_arg: *mut c_void) {
    MARK.store(MARK.load(Ordering::SeqCst).wrapping_add(10), Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn slice_a(_arg: *mut c_void) {
    MARK.fetch_add(1, Ordering::SeqCst);
    xPortSysTickHandler();
    MARK.fetch_add(10, Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn slice_b(_arg: *mut c_void) {
    MARK.fetch_add(100, Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn consumer(_arg: *mut c_void) {
    let mut out = 0u32;
    let queue = QUEUE.load(Ordering::SeqCst) as QueueHandle_t;
    let code = xQueueReceive(queue, &mut out as *mut u32 as *mut c_void, portMAX_DELAY);
    if code == pdPASS {
        MARK.store(out, Ordering::SeqCst);
    }
    vTaskEndScheduler();
}

extern "C" fn producer(_arg: *mut c_void) {
    let item = 42u32;
    let queue = QUEUE.load(Ordering::SeqCst) as QueueHandle_t;
    let _ = xQueueSend(queue, &item as *const u32 as *const c_void, portMAX_DELAY);
}

extern "C" fn event_waiter(_arg: *mut c_void) {
    let group = GROUP.load(Ordering::SeqCst) as EventGroupHandle_t;
    let bits = xEventGroupWaitBits(group, 0x1, pdTRUE, pdFALSE, portMAX_DELAY);
    MARK.store(bits, Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn event_setter(_arg: *mut c_void) {
    let group = GROUP.load(Ordering::SeqCst) as EventGroupHandle_t;
    let _ = xEventGroupSetBits(group, 0x1);
}

extern "C" fn notify_waiter(_arg: *mut c_void) {
    let mut value = 0u32;
    let code = xTaskNotifyWait(0, 0xFFFF_FFFF, &mut value, portMAX_DELAY);
    if code == pdPASS {
        MARK.store(value, Ordering::SeqCst);
    }
    vTaskEndScheduler();
}

extern "C" fn notify_setter(_arg: *mut c_void) {
    let task = TIMER.load(Ordering::SeqCst) as TaskHandle_t;
    let _ = xTaskGenericNotify(task, 0, 0x5, eNotifyAction::eSetBits, core::ptr::null_mut());
}

extern "C" fn timer_cb(_timer: TimerHandle_t) {
    MARK.fetch_add(1, Ordering::SeqCst);
}

extern "C" fn timer_watcher(_arg: *mut c_void) {
    vTaskDelay(4);
    vTaskEndScheduler();
}

extern "C" fn suspend_self(_arg: *mut c_void) {
    vTaskSuspend(core::ptr::null_mut());
    MARK.store(1, Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn resume_other(_arg: *mut c_void) {
    let task = TIMER.load(Ordering::SeqCst) as TaskHandle_t;
    vTaskResume(task);
}

extern "C" fn delay_until_worker(_arg: *mut c_void) {
    let mut previous = xTaskGetTickCount();
    let delayed = xTaskDelayUntil(&mut previous, 2);
    MARK.store(if delayed == pdTRUE { previous } else { 0 }, Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn priority_worker(_arg: *mut c_void) {
    vTaskPrioritySet(core::ptr::null_mut(), 3);
    MARK.store(uxTaskPriorityGet(core::ptr::null_mut()), Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn delete_other(_arg: *mut c_void) {
    let task = TIMER.load(Ordering::SeqCst) as TaskHandle_t;
    vTaskDelete(task);
    MARK.store(1, Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn block_forever(_arg: *mut c_void) {
    vTaskDelay(portMAX_DELAY);
    MARK.store(9, Ordering::SeqCst);
    vTaskEndScheduler();
}

fn spawn(entry: oxide_rtos::TaskFunction_t, label: &CStr, priority: u32, handle: *mut TaskHandle_t) {
    let code = xTaskCreate(entry, name(label), 2048, core::ptr::null_mut(), priority, handle);
    assert_eq!(code, pdPASS);
}

#[test]
fn delay_wakes_after_three_ticks() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    spawn(Some(delay_worker), c"delay", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 3);
    assert_eq!(xTaskGetSchedulerState(), taskSCHEDULER_NOT_STARTED);
}

#[test]
fn higher_task_preempts_inside_a_kernel_call() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    SAW_HIGH.store(false, Ordering::SeqCst);
    set_preemption(true);
    spawn(Some(low_creates_high), c"low", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert!(SAW_HIGH.load(Ordering::SeqCst));
    assert_eq!(MARK.load(Ordering::SeqCst), 2);
}

#[test]
fn cooperative_create_does_not_preempt() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    SAW_HIGH.store(false, Ordering::SeqCst);
    set_preemption(false);
    spawn(Some(low_creates_high), c"coop", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert!(!SAW_HIGH.load(Ordering::SeqCst));
    assert_eq!(MARK.load(Ordering::SeqCst), 1);
}

#[test]
fn critical_section_defers_the_switch() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    set_preemption(true);
    spawn(Some(crit_low), c"crit", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 11);
}

#[test]
fn tick_rotates_equal_priority_tasks() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    set_preemption(true);
    spawn(Some(slice_a), c"slice-a", 1, core::ptr::null_mut());
    spawn(Some(slice_b), c"slice-b", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 101);
}

#[test]
fn queue_copies_the_value_to_a_higher_waiter() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    let queue = xQueueCreate(1, 4);
    QUEUE.store(queue, Ordering::SeqCst);
    spawn(Some(consumer), c"consumer", 2, core::ptr::null_mut());
    spawn(Some(producer), c"producer", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 42);
}

#[test]
fn event_group_wakes_a_waiter() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    let group = xEventGroupCreate();
    GROUP.store(group, Ordering::SeqCst);
    spawn(Some(event_waiter), c"evt-wait", 2, core::ptr::null_mut());
    spawn(Some(event_setter), c"evt-set", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst) & 0x1, 0x1);
}

#[test]
fn notification_wakes_a_waiter() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    spawn(Some(notify_waiter), c"ntf-wait", 2, &mut handle);
    TIMER.store(handle, Ordering::SeqCst);
    spawn(Some(notify_setter), c"ntf-set", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 0x5);
}

#[test]
fn one_shot_timer_callback_runs_in_the_timer_task() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    let timer = xTimerCreate(name(c"once"), 2, pdFALSE, core::ptr::null_mut(), Some(timer_cb));
    assert!(!timer.is_null());
    assert_eq!(xTimerStart(timer, 0), pdPASS);
    spawn(Some(timer_watcher), c"watch", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 1);
}

#[test]
fn suspend_and_resume() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    spawn(Some(suspend_self), c"sus", 2, &mut handle);
    TIMER.store(handle, Ordering::SeqCst);
    spawn(Some(resume_other), c"res", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 1);
}

#[test]
fn delay_until_reports_that_it_waited() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    spawn(Some(delay_until_worker), c"until", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 2);
}

#[test]
fn priority_set_is_visible_to_priority_get() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    spawn(Some(priority_worker), c"prio", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 3);
}

#[test]
fn deleted_task_does_not_run() {
    let _guard = test_lock();
    MARK.store(0, Ordering::SeqCst);
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    spawn(Some(block_forever), c"gone", 2, &mut handle);
    TIMER.store(handle, Ordering::SeqCst);
    spawn(Some(delete_other), c"deleter", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(MARK.load(Ordering::SeqCst), 1);
    let _ = eTaskState::eDeleted;
}

#[test]
fn scheduler_returns_to_the_caller() {
    let _guard = test_lock();
    spawn(Some(delay_worker), c"back", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(xTaskGetSchedulerState(), taskSCHEDULER_NOT_STARTED);
}

static DELAYS_THAT_WAITED: AtomicU32 = AtomicU32::new(0);
static LONG_DELAY_TICKS: AtomicU32 = AtomicU32::new(0);

extern "C" fn many_delays(_arg: *mut c_void) {
    for _ in 0..2000 {
        let before = xTaskGetTickCount();
        vTaskDelay(1);
        if xTaskGetTickCount().wrapping_sub(before) == 1 {
            DELAYS_THAT_WAITED.fetch_add(1, Ordering::SeqCst);
        }
    }
    let before = xTaskGetTickCount();
    vTaskDelay(10);
    LONG_DELAY_TICKS.store(xTaskGetTickCount().wrapping_sub(before), Ordering::SeqCst);
    vTaskEndScheduler();
}

#[test]
fn every_delay_blocks_for_its_tick_count_after_many_wake_ticks() {
    let _guard = test_lock();
    DELAYS_THAT_WAITED.store(0, Ordering::SeqCst);
    LONG_DELAY_TICKS.store(0, Ordering::SeqCst);
    spawn(Some(many_delays), c"many", 1, core::ptr::null_mut());
    vTaskStartScheduler();
    assert_eq!(DELAYS_THAT_WAITED.load(Ordering::SeqCst), 2000);
    assert_eq!(LONG_DELAY_TICKS.load(Ordering::SeqCst), 10);
}
