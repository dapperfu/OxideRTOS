//! Scheduler entry, task services, and the host context switch.
//!
//! @relation(SRS-TASK-001)

use super::{extra, queue, Kernel, Phase, Task};
use crate::config::{
    self, configCHECK_FOR_STACK_OVERFLOW, configMAX_TASK_NAME_LEN, configUSE_IDLE_HOOK, configUSE_MALLOC_FAILED_HOOK,
    configUSE_TICK_HOOK, configUSE_TIMERS,
};
use crate::port;
use crate::types::*;
use core::cell::UnsafeCell;
use core::ffi::{c_char, c_void};
use core::ptr;
use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

const MIN_STACK_WORDS: u32 = 64;

struct Slot(UnsafeCell<Kernel>);

// SAFETY: `with_kernel` ends the borrow before any context switch. Host tests take `test_lock`
// so only one test uses the kernel in a process.
unsafe impl Sync for Slot {}

static KERNEL: Slot = Slot(UnsafeCell::new(Kernel::empty()));
static READY: AtomicBool = AtomicBool::new(false);
/// @relation(LLR-KRN-006-05)
static PENDING_ASSERT: AtomicBool = AtomicBool::new(false);
/// @relation(LLR-KRN-006-01)
static OVERFLOW: AtomicPtr<Task> = AtomicPtr::new(ptr::null_mut());
/// @relation(SRS-STATE-002)
#[cfg(feature = "test-hooks")]
static OMIT_IDLE_MEMORY: AtomicBool = AtomicBool::new(false);

const _: () = assert!(core::mem::size_of::<Task>() <= core::mem::size_of::<StaticTask_t>());

/// Borrow the kernel. The closure must not switch context.
pub(super) fn with_kernel<R>(body: impl FnOnce(&mut Kernel) -> R) -> R {
    // SAFETY: the kernel lives for the process. The closure returns before `reschedule` switches.
    unsafe {
        let kernel = &mut *KERNEL.0.get();
        if !READY.swap(true, Ordering::SeqCst) {
            kernel.reset();
        }
        body(kernel)
    }
}

/// @relation(LLR-KRN-006-05)
/// @relation(SRS-KRN-007)
pub(super) fn pend_assert() {
    PENDING_ASSERT.store(true, Ordering::SeqCst);
}

/// @relation(LLR-KRN-006-05)
/// @relation(SRS-KRN-007)
pub(super) fn flush_assert() {
    if PENDING_ASSERT.swap(false, Ordering::SeqCst) && with_kernel(|kernel| kernel.asserts) {
        call_assert_hook();
    }
}

/// @relation(LLR-KRN-006-04)
/// @relation(SRS-KRN-007)
pub(super) fn malloc_failed() {
    if configUSE_MALLOC_FAILED_HOOK != 0 {
        call_malloc_hook();
    }
}

pub(super) fn reschedule() {
    let switch = with_kernel(|kernel| kernel.plan());
    report_overflow();
    if let Some((old, new)) = switch {
        // SAFETY: `plan` returned stack-pointer slots owned by the kernel or a live task.
        // The kernel borrow has ended.
        unsafe { port::switch(old, new) }
    }
}

/// @relation(LLR-KRN-006-01)
/// @relation(SRS-KRN-007)
fn report_overflow() {
    let task = OVERFLOW.swap(ptr::null_mut(), Ordering::SeqCst);
    if !task.is_null() {
        let name = unsafe { (*task).name.as_mut_ptr().cast::<c_char>() };
        call_overflow_hook(task.cast(), name);
    }
}

impl Kernel {
    /// @relation(SRS-STATE-005)
    fn plan(&mut self) -> Option<(*mut u64, *mut u64)> {
        if !self.running || self.suspend != 0 || self.in_isr || self.crit != 0 || self.irq_masked {
            return None;
        }
        let next = self.pick();
        if next.is_null() {
            return None;
        }
        let current = self.current;
        if !current.is_null() && unsafe { (*current).on_ready && (*current).phase == Phase::Running } {
            let higher = unsafe { (*next).eff_prio > (*current).eff_prio };
            if next == current || !(self.yield_pending || (self.preempt && higher)) {
                self.yield_pending = false;
                return None;
            }
        }
        if self.overflowed(current) {
            OVERFLOW.store(current, Ordering::SeqCst);
        }
        let old = if current.is_null() {
            &raw mut self.sched_sp
        } else {
            unsafe { &raw mut (*current).sp }
        };
        if !current.is_null() && unsafe { (*current).phase == Phase::Running } {
            unsafe { (*current).phase = Phase::Ready };
        }
        unsafe {
            (*next).phase = Phase::Running;
            (*next).booted = true;
            self.current = next;
        }
        self.yield_pending = false;
        let new = unsafe { &raw mut (*next).sp };
        Some((old, new))
    }

    /// @relation(LLR-KRN-006-01)
    fn overflowed(&self, task: *mut Task) -> bool {
        if configCHECK_FOR_STACK_OVERFLOW < 2 || task.is_null() {
            return false;
        }
        unsafe {
            let base = (*task).stack;
            if base.is_null() || (*task).stack_bytes < 16 {
                return false;
            }
            for index in 0..16 {
                if *base.add(index) != 0xA5 {
                    return true;
                }
            }
        }
        false
    }

    /// @relation(SRS-STATE-001)
    /// @relation(SRS-STATE-006)
    fn scheduler_state(&self) -> BaseType_t {
        if !self.running {
            taskSCHEDULER_NOT_STARTED
        } else if self.suspend > 0 {
            taskSCHEDULER_SUSPENDED
        } else {
            taskSCHEDULER_RUNNING
        }
    }

    /// @relation(SRS-STATE-007)
    fn end_delay(&mut self) {
        let task = self.current;
        if !task.is_null() {
            // SAFETY: `task` is the running task, back from its delay.
            unsafe { (*task).timed_out = false };
        }
    }

    pub(super) fn resolve_task(&self, handle: TaskHandle_t) -> *mut Task {
        if handle.is_null() {
            self.current
        } else {
            handle.cast()
        }
    }

    fn paint(stack: *mut u8, bytes: usize) {
        unsafe {
            for index in 0..bytes {
                *stack.add(index) = 0xA5;
            }
        }
    }

    fn install(&mut self, task: *mut Task, stack: *mut u8, bytes: usize) {
        Self::paint(stack, bytes);
        unsafe {
            (*task).stack = stack;
            (*task).stack_bytes = bytes;
            (*task).sp = port::prepare_stack(stack, bytes, oxide_task_trampoline as *const () as usize);
        }
    }

    fn spawn(
        &mut self,
        place: *mut Task,
        stack: *mut u8,
        words: u32,
        entry: TaskFunction_t,
        param: *mut c_void,
        priority: usize,
        name: *const c_char,
        static_alloc: bool,
        owned_stack: *mut u8,
    ) -> *mut Task {
        if place.is_null() || stack.is_null() || words < MIN_STACK_WORDS {
            return ptr::null_mut();
        }
        let priority = self.clamp_priority(priority);
        let bytes = (words as usize).saturating_mul(core::mem::size_of::<StackType_t>());
        unsafe {
            ptr::write(place, Task::blank());
            copy_name(&mut (*place).name, name);
            (*place).entry = entry;
            (*place).param = param;
            (*place).base_prio = priority;
            (*place).eff_prio = priority;
            (*place).static_alloc = static_alloc;
            (*place).stack_owned = owned_stack;
            (*place).live = true;
        }
        self.install(place, stack, bytes);
        self.link_registry(place);
        self.add_ready(place);
        self.note_preempt(place);
        place
    }

    /// @relation(SRS-KRN-004)
    /// @relation(SRS-KRN-005)
    fn create_system(&mut self, entry: TaskFunction_t, priority: usize, name: *const c_char, idle: bool) -> *mut Task {
        let (tcb, stack, words) = if idle { idle_memory() } else { timer_memory() };
        if tcb.is_null() || stack.is_null() || words < MIN_STACK_WORDS {
            return ptr::null_mut();
        }
        let bytes = stack.cast::<u8>();
        self.spawn(
            tcb.cast(),
            bytes,
            words,
            entry,
            ptr::null_mut(),
            priority,
            name,
            true,
            ptr::null_mut(),
        )
    }

    fn reap(&mut self) {
        let mut task = self.termination;
        self.termination = ptr::null_mut();
        while !task.is_null() {
            let next = unsafe { (*task).term_next };
            self.unlink_registry(task);
            unsafe {
                if !(*task).static_alloc {
                    if !(*task).stack_owned.is_null() {
                        self.heap.free((*task).stack_owned.cast());
                    }
                    self.heap.free(task.cast());
                } else {
                    (*task).live = false;
                }
            }
            task = next;
        }
    }

    fn delete_task(&mut self, task: *mut Task) {
        if task.is_null() || unsafe { (*task).phase == Phase::Deleted } {
            return;
        }
        if task == self.idle {
            self.raise_assert();
            return;
        }
        self.remove_ready(task);
        unsafe {
            if (*task).on_delay {
                self.delayed_tasks = self.delayed_tasks.saturating_sub(1);
                (*task).on_delay = false;
            }
            self.task_trie.remove(&mut (*task).wake);
        }
        queue::unlink_waiter(self, task);
        extra::clear_event_wait(self, task);
        extra::clear_stream_wait(task);
        unsafe {
            (*task).phase = Phase::Deleted;
            (*task).term_next = self.termination;
            self.termination = task;
        }
        if task == self.current {
            self.yield_pending = true;
        }
    }

    fn task_state(&self, task: *mut Task) -> eTaskState {
        if task.is_null() || unsafe { !(*task).live && (*task).phase != Phase::Deleted } {
            return eTaskState::eInvalid;
        }
        unsafe {
            if (*task).phase == Phase::Deleted {
                return eTaskState::eDeleted;
            }
            if task == self.current && self.running {
                return eTaskState::eRunning;
            }
            match (*task).phase {
                Phase::Blocked => eTaskState::eBlocked,
                Phase::Suspended => {
                    if (*task).on_event || (*task).waiting_notify {
                        eTaskState::eBlocked
                    } else {
                        eTaskState::eSuspended
                    }
                }
                Phase::Ready | Phase::Running => eTaskState::eReady,
                Phase::Deleted => eTaskState::eDeleted,
            }
        }
    }
}

fn copy_name(dst: &mut [u8], name: *const c_char) {
    dst.fill(0);
    if name.is_null() {
        return;
    }
    unsafe {
        for (index, slot) in dst.iter_mut().enumerate().take(configMAX_TASK_NAME_LEN - 1) {
            let byte = *name.add(index) as u8;
            if byte == 0 {
                break;
            }
            *slot = byte;
        }
    }
}

fn names_equal(stored: &[u8], query: *const c_char) -> bool {
    if query.is_null() {
        return false;
    }
    for (index, left) in stored.iter().copied().enumerate() {
        let right = unsafe { *query.add(index) as u8 };
        if left != right {
            return false;
        }
        if left == 0 {
            return true;
        }
    }
    true
}

/// First instructions of a task. The task body runs, then the task deletes itself.
#[no_mangle]
extern "C" fn oxide_task_trampoline() {
    let (entry, param) = with_kernel(|kernel| {
        let task = kernel.current;
        unsafe { ((*task).entry, (*task).param) }
    });
    if let Some(entry) = entry {
        entry(param);
    }
    vTaskDelete(ptr::null_mut());
    loop {
        reschedule();
    }
}

/// @relation(SRS-KRN-004)
/// @relation(LLR-KRN-006-02)
/// @relation(SRS-KRN-007)
extern "C" fn idle_entry(_param: *mut c_void) {
    loop {
        with_kernel(Kernel::reap);
        if configUSE_IDLE_HOOK != 0 {
            let masked = with_kernel(|kernel| kernel.irq_masked || kernel.crit != 0);
            if !masked {
                call_idle_hook();
            }
        }
        let ticked = with_kernel(|kernel| {
            if kernel.delayed_tasks > 0 && kernel.suspend == 0 && kernel.crit == 0 && !kernel.irq_masked {
                kernel.advance_one_tick();
                true
            } else {
                false
            }
        });
        if ticked && configUSE_TICK_HOOK != 0 {
            run_tick_hook();
            with_kernel(|kernel| kernel.tick_hook_due = false);
        }
        if with_kernel(|kernel| kernel.preempt) {
            reschedule();
        } else {
            vTaskYield();
        }
    }
}

/// @relation(LLR-KRN-006-03)
/// @relation(SRS-KRN-007)
///
/// Call the tick hook in interrupt context, as tick processing does.
fn run_tick_hook() {
    let was = with_kernel(|kernel| core::mem::replace(&mut kernel.in_isr, true));
    call_tick_hook();
    with_kernel(|kernel| kernel.in_isr = was);
}

fn apply_pended() {
    loop {
        let more = with_kernel(|kernel| {
            if kernel.pended_ticks == 0 || kernel.suspend != 0 || kernel.crit != 0 || kernel.irq_masked {
                return false;
            }
            kernel.pended_ticks -= 1;
            kernel.advance_one_tick();
            true
        });
        if !more {
            break;
        }
        let hooked = with_kernel(|kernel| {
            let hooked = kernel.hooked_ticks > 0;
            kernel.hooked_ticks = kernel.hooked_ticks.saturating_sub(1);
            hooked
        });
        if !hooked && configUSE_TICK_HOOK != 0 {
            run_tick_hook();
        }
        with_kernel(|kernel| kernel.tick_hook_due = false);
    }
}

/// @relation(SRS-TASK-001)
///
/// Create a task using the kernel heap. `stack_depth` is a count of [`StackType_t`] words.
///
/// # Examples
///
/// ```
/// extern "C" fn worker(_arg: *mut core::ffi::c_void) {}
/// let code = oxide_rtos::xTaskCreate(Some(worker), c"worker".as_ptr(), 256, core::ptr::null_mut(), 1, core::ptr::null_mut());
/// assert_eq!(code, oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xTaskCreate(
    code: TaskFunction_t,
    name: *const c_char,
    stack_depth: u32,
    param: *mut c_void,
    priority: UBaseType_t,
    created: *mut TaskHandle_t,
) -> BaseType_t {
    let handle = with_kernel(|kernel| {
        let bytes = (stack_depth as usize).saturating_mul(core::mem::size_of::<StackType_t>());
        let place = kernel.heap.alloc(core::mem::size_of::<Task>()).cast::<Task>();
        let stack = kernel.heap.alloc(bytes);
        if place.is_null() || stack.is_null() {
            if !place.is_null() {
                kernel.heap.free(place.cast());
            }
            if !stack.is_null() {
                kernel.heap.free(stack);
            }
            return ptr::null_mut();
        }
        kernel.spawn(
            place,
            stack.cast(),
            stack_depth,
            code,
            param,
            priority as usize,
            name,
            false,
            stack.cast(),
        )
    });
    flush_assert();
    if handle.is_null() {
        malloc_failed();
        return errCOULD_NOT_ALLOCATE_REQUIRED_MEMORY;
    }
    if !created.is_null() {
        unsafe {
            *created = handle.cast();
        }
    }
    reschedule();
    pdPASS
}

/// @relation(SRS-TASK-002)
///
/// Create a task in caller storage. The returned handle is the address of `tcb`.
///
/// # Examples
///
/// ```
/// use oxide_rtos::{StackType_t, StaticTask_t};
/// extern "C" fn worker(_arg: *mut core::ffi::c_void) {}
/// let mut tcb = StaticTask_t { bytes: [0; 768] };
/// let mut stack = [0 as StackType_t; 256];
/// let handle = oxide_rtos::xTaskCreateStatic(Some(worker), c"worker".as_ptr(), 256, core::ptr::null_mut(), 1, stack.as_mut_ptr(), &mut tcb);
/// assert_eq!(handle, &mut tcb as *mut _ as *mut core::ffi::c_void);
/// ```
#[no_mangle]
pub extern "C" fn xTaskCreateStatic(
    code: TaskFunction_t,
    name: *const c_char,
    stack_depth: u32,
    param: *mut c_void,
    priority: UBaseType_t,
    stack: *mut StackType_t,
    tcb: *mut StaticTask_t,
) -> TaskHandle_t {
    if stack.is_null() || tcb.is_null() {
        return ptr::null_mut();
    }
    let handle = with_kernel(|kernel| {
        kernel.spawn(
            tcb.cast(),
            stack.cast(),
            stack_depth,
            code,
            param,
            priority as usize,
            name,
            true,
            ptr::null_mut(),
        )
    });
    flush_assert();
    reschedule();
    handle.cast()
}

/// @relation(SRS-TASK-004)
///
/// Delete a task. A null handle deletes the calling task. Storage is reclaimed by the idle task.
///
/// # Examples
///
/// ```
/// oxide_rtos::vTaskDelete(core::ptr::null_mut());
/// ```
#[no_mangle]
pub extern "C" fn vTaskDelete(task: TaskHandle_t) {
    with_kernel(|kernel| {
        let task = kernel.resolve_task(task);
        kernel.delete_task(task);
    });
    flush_assert();
    reschedule();
}

/// @relation(SRS-TASK-005)
///
/// Delay the calling task. A delay of 0 yields. Before the scheduler starts, the call returns.
///
/// # Examples
///
/// ```
/// oxide_rtos::vTaskDelay(0);
/// assert_eq!(oxide_rtos::xTaskGetSchedulerState(), oxide_rtos::taskSCHEDULER_NOT_STARTED);
/// ```
#[no_mangle]
pub extern "C" fn vTaskDelay(ticks: TickType_t) {
    if ticks == 0 {
        vTaskYield();
        return;
    }
    let blocked = with_kernel(|kernel| {
        if !kernel.task_context() {
            if kernel.running {
                kernel.raise_assert();
            }
            return false;
        }
        let wake = if ticks == portMAX_DELAY {
            None
        } else {
            Some(kernel.tick.wrapping_add(ticks))
        };
        kernel.block_current(wake, ptr::null_mut(), false);
        true
    });
    flush_assert();
    if blocked {
        reschedule();
        with_kernel(Kernel::end_delay);
    }
}

/// @relation(SRS-TASK-006)
///
/// Delay until an absolute wake time. `previous` is updated to the next wake time.
///
/// # Examples
///
/// ```
/// let mut previous = 0;
/// assert_eq!(oxide_rtos::xTaskDelayUntil(&mut previous, 5), oxide_rtos::pdFALSE);
/// ```
#[no_mangle]
pub extern "C" fn xTaskDelayUntil(previous: *mut TickType_t, increment: TickType_t) -> BaseType_t {
    if previous.is_null() || increment == 0 {
        return pdFALSE;
    }
    let blocked = with_kernel(|kernel| {
        let last = unsafe { *previous };
        let wake = last.wrapping_add(increment);
        unsafe { *previous = wake };
        let tick = kernel.tick;
        let should = if tick < last {
            wake < last && wake > tick
        } else {
            wake < last || wake > tick
        };
        if !should || !kernel.task_context() {
            return false;
        }
        kernel.block_current(Some(wake), ptr::null_mut(), false);
        true
    });
    flush_assert();
    if blocked {
        reschedule();
        with_kernel(Kernel::end_delay);
        return pdTRUE;
    }
    pdFALSE
}

/// @relation(SRS-TASK-007)
///
/// Suspend a task. A null handle suspends the calling task.
///
/// # Examples
///
/// ```
/// oxide_rtos::vTaskSuspend(core::ptr::null_mut());
/// ```
#[no_mangle]
pub extern "C" fn vTaskSuspend(task: TaskHandle_t) {
    with_kernel(|kernel| {
        let task = kernel.resolve_task(task);
        if task.is_null() {
            return;
        }
        kernel.remove_ready(task);
        unsafe {
            if (*task).on_delay {
                kernel.delayed_tasks = kernel.delayed_tasks.saturating_sub(1);
                (*task).on_delay = false;
            }
            kernel.task_trie.remove(&mut (*task).wake);
            (*task).phase = Phase::Suspended;
            (*task).on_event = false;
            (*task).waiting_notify = false;
        }
        queue::unlink_waiter(kernel, task);
        extra::clear_event_wait(kernel, task);
        extra::clear_stream_wait(task);
        if task == kernel.current {
            kernel.yield_pending = true;
        }
    });
    reschedule();
}

/// @relation(SRS-TASK-007)
///
/// Resume a suspended task.
///
/// # Examples
///
/// ```
/// oxide_rtos::vTaskResume(core::ptr::null_mut());
/// ```
#[no_mangle]
pub extern "C" fn vTaskResume(task: TaskHandle_t) {
    with_kernel(|kernel| resume_task(kernel, task.cast()));
    reschedule();
}

fn resume_task(kernel: &mut Kernel, task: *mut Task) -> bool {
    if task.is_null() || unsafe { (*task).phase != Phase::Suspended } {
        return false;
    }
    unsafe {
        (*task).phase = Phase::Ready;
    }
    kernel.add_ready(task);
    kernel.note_preempt(task);
    true
}

/// @relation(SRS-TASK-007)
///
/// Resume a suspended task from interrupt context. This does not block.
///
/// # Examples
///
/// ```
/// let mut woken = 0;
/// assert_eq!(oxide_rtos::xTaskResumeFromISR(core::ptr::null_mut(), &mut woken), oxide_rtos::pdFALSE);
/// ```
#[no_mangle]
pub extern "C" fn xTaskResumeFromISR(task: TaskHandle_t, woken: *mut BaseType_t) -> BaseType_t {
    let higher = with_kernel(|kernel| {
        if !kernel.in_isr {
            kernel.raise_assert();
        }
        let resumed = resume_task(kernel, task.cast());
        resumed && kernel.yield_pending
    });
    flush_assert();
    if !woken.is_null() && higher {
        unsafe {
            *woken = pdTRUE;
        }
    }
    if higher {
        pdTRUE
    } else {
        pdFALSE
    }
}

/// @relation(SRS-TASK-008)
///
/// Set the base priority of a task. A null handle names the calling task.
///
/// # Examples
///
/// ```
/// oxide_rtos::vTaskPrioritySet(core::ptr::null_mut(), 1);
/// ```
#[no_mangle]
pub extern "C" fn vTaskPrioritySet(task: TaskHandle_t, priority: UBaseType_t) {
    with_kernel(|kernel| {
        let task = kernel.resolve_task(task);
        if task.is_null() {
            return;
        }
        let priority = kernel.clamp_priority(priority as usize);
        unsafe {
            (*task).base_prio = priority;
            if (*task).mutexes_held == 0 || priority > (*task).eff_prio {
                kernel.set_effective(task, priority);
            }
        }
        kernel.note_preempt(task);
        if task == kernel.current {
            kernel.yield_pending = true;
        }
    });
    flush_assert();
    reschedule();
}

/// @relation(SRS-TASK-008)
///
/// Return the effective priority of a task. A null handle names the calling task.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::uxTaskPriorityGet(core::ptr::null_mut()), 0);
/// ```
#[no_mangle]
pub extern "C" fn uxTaskPriorityGet(task: TaskHandle_t) -> UBaseType_t {
    with_kernel(|kernel| {
        let task = kernel.resolve_task(task);
        if task.is_null() {
            0
        } else {
            unsafe { (*task).eff_prio as UBaseType_t }
        }
    })
}

/// @relation(SRS-TASK-008)
///
/// Return the effective priority from interrupt context.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::uxTaskPriorityGetFromISR(core::ptr::null_mut()), 0);
/// ```
#[no_mangle]
pub extern "C" fn uxTaskPriorityGetFromISR(task: TaskHandle_t) -> UBaseType_t {
    let value = with_kernel(|kernel| {
        if !kernel.in_isr {
            kernel.raise_assert();
        }
        let task = if task.is_null() { kernel.current } else { task.cast() };
        if task.is_null() {
            0
        } else {
            unsafe { (*task).eff_prio as UBaseType_t }
        }
    });
    flush_assert();
    value
}

/// @relation(SRS-TASK-009)
///
/// Yield to another ready task of equal priority.
///
/// # Examples
///
/// ```
/// oxide_rtos::vTaskYield();
/// ```
#[no_mangle]
pub extern "C" fn vTaskYield() {
    with_kernel(|kernel| {
        let task = kernel.current;
        if task.is_null() || !kernel.running {
            return;
        }
        let prio = unsafe { (*task).eff_prio };
        if prio < crate::config::configMAX_PRIORITIES && kernel.ready_len[prio] > 1 {
            kernel.remove_ready(task);
            kernel.add_ready(task);
        }
        kernel.yield_pending = true;
    });
    reschedule();
}

/// @relation(SRS-TASK-009)
///
/// Yield the processor.
///
/// # Examples
///
/// ```
/// oxide_rtos::taskYIELD();
/// ```
#[no_mangle]
pub extern "C" fn taskYIELD() {
    vTaskYield();
}

/// @relation(SRS-TASK-009)
///
/// Yield from a port interrupt handler.
///
/// # Examples
///
/// ```
/// oxide_rtos::vPortYield();
/// ```
#[no_mangle]
pub extern "C" fn vPortYield() {
    vTaskYield();
}

/// @relation(SRS-TASK-010)
///
/// Return the state the reference reports for this task.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::eTaskGetState(core::ptr::null_mut()), oxide_rtos::eTaskState::eInvalid);
/// ```
#[no_mangle]
pub extern "C" fn eTaskGetState(task: TaskHandle_t) -> eTaskState {
    with_kernel(|kernel| kernel.task_state(task.cast()))
}

/// @relation(SRS-TASK-011)
///
/// Return unused stack words below the high-water mark. The stack is painted with `0xA5`.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::uxTaskGetStackHighWaterMark(core::ptr::null_mut()), 0);
/// ```
#[no_mangle]
pub extern "C" fn uxTaskGetStackHighWaterMark(task: TaskHandle_t) -> UBaseType_t {
    with_kernel(|kernel| {
        let task = kernel.resolve_task(task);
        if task.is_null() {
            return 0;
        }
        unsafe {
            let base = (*task).stack;
            let bytes = (*task).stack_bytes;
            if base.is_null() {
                return 0;
            }
            let mut unused = 0usize;
            while unused < bytes && *base.add(unused) == 0xA5 {
                unused += 1;
            }
            (unused / core::mem::size_of::<StackType_t>()) as UBaseType_t
        }
    })
}

/// @relation(SRS-TASK-011)
///
/// Return the task name stored in the task record.
///
/// # Examples
///
/// ```
/// assert!(oxide_rtos::pcTaskGetName(core::ptr::null_mut()).is_null());
/// ```
#[no_mangle]
pub extern "C" fn pcTaskGetName(task: TaskHandle_t) -> *const c_char {
    with_kernel(|kernel| {
        let task = kernel.resolve_task(task);
        if task.is_null() {
            ptr::null()
        } else {
            unsafe { (*task).name.as_ptr().cast() }
        }
    })
}

/// @relation(SRS-TASK-011)
///
/// Return the calling task. The result is null before the scheduler starts.
///
/// # Examples
///
/// ```
/// assert!(oxide_rtos::xTaskGetCurrentTaskHandle().is_null());
/// ```
#[no_mangle]
pub extern "C" fn xTaskGetCurrentTaskHandle() -> TaskHandle_t {
    with_kernel(|kernel| kernel.current.cast())
}

/// @relation(SRS-TASK-011)
///
/// Return the idle task handle after the scheduler has created it.
///
/// # Examples
///
/// ```
/// assert!(oxide_rtos::xTaskGetIdleTaskHandle().is_null());
/// ```
#[no_mangle]
pub extern "C" fn xTaskGetIdleTaskHandle() -> TaskHandle_t {
    with_kernel(|kernel| kernel.idle.cast())
}

/// @relation(SRS-TASK-011)
///
/// Find a task by the name stored in its record. The scan releases the kernel between tasks.
///
/// # Examples
///
/// ```
/// assert!(oxide_rtos::xTaskGetHandle(c"missing".as_ptr()).is_null());
/// ```
#[no_mangle]
pub extern "C" fn xTaskGetHandle(name: *const c_char) -> TaskHandle_t {
    let mut cursor = with_kernel(|kernel| kernel.registry);
    while !cursor.is_null() {
        let mut stored = [0u8; configMAX_TASK_NAME_LEN];
        let next = with_kernel(|_| unsafe {
            stored = (*cursor).name;
            (*cursor).all_next
        });
        if names_equal(&stored, name) {
            return cursor.cast();
        }
        cursor = next;
    }
    ptr::null_mut()
}

/// @relation(SRS-TASK-011)
///
/// Return the number of tasks, including tasks deleted and not yet reaped.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::uxTaskGetNumberOfTasks(), 0);
/// ```
#[no_mangle]
pub extern "C" fn uxTaskGetNumberOfTasks() -> UBaseType_t {
    with_kernel(|kernel| kernel.task_count)
}

/// @relation(SRS-TASK-012)
///
/// Wake a task that is blocked in a delay or on an object. The wait returns the abort status.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::xTaskAbortDelay(core::ptr::null_mut()), oxide_rtos::pdFAIL);
/// ```
#[no_mangle]
pub extern "C" fn xTaskAbortDelay(task: TaskHandle_t) -> BaseType_t {
    let code = with_kernel(|kernel| {
        let task = task.cast::<Task>();
        if task.is_null() || unsafe { (*task).phase != Phase::Blocked } {
            return pdFAIL;
        }
        unsafe {
            (*task).aborted = true;
        }
        kernel.wake_task(task, false);
        pdPASS
    });
    reschedule();
    code
}

/// @relation(SRS-TASK-013)
///
/// Return the tick count. Before the scheduler starts the count is 0.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::xTaskGetTickCount(), 0);
/// ```
#[no_mangle]
pub extern "C" fn xTaskGetTickCount() -> TickType_t {
    with_kernel(|kernel| kernel.tick)
}

/// @relation(SRS-TASK-013)
///
/// Return the tick count from interrupt context.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::xTaskGetTickCountFromISR(), 0);
/// ```
#[no_mangle]
pub extern "C" fn xTaskGetTickCountFromISR() -> TickType_t {
    let tick = with_kernel(|kernel| {
        if !kernel.in_isr {
            kernel.raise_assert();
        }
        kernel.tick
    });
    flush_assert();
    tick
}

/// @relation(SRS-STATE-002)
/// @relation(SRS-TMR-005)
/// @relation(SRS-KRN-004)
/// @relation(SRS-KRN-005)
///
/// Create the idle task and, when timers are enabled, the timer task, then switch to the highest ready task.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::xTaskGetSchedulerState(), oxide_rtos::taskSCHEDULER_NOT_STARTED);
/// ```
#[no_mangle]
pub extern "C" fn vTaskStartScheduler() {
    let started = with_kernel(|kernel| {
        if kernel.running {
            return false;
        }
        let idle = kernel.create_system(Some(idle_entry), 0, c"IDLE".as_ptr(), true);
        if idle.is_null() {
            return false;
        }
        kernel.idle = idle;
        if configUSE_TIMERS != 0 {
            let timer = kernel.create_system(
                Some(extra::oxide_timer_task),
                config::configTIMER_TASK_PRIORITY,
                c"Tmr Svc".as_ptr(),
                false,
            );
            if timer.is_null() {
                return false;
            }
            kernel.timer_task = timer;
        }
        kernel.running = true;
        kernel.yield_pending = true;
        true
    });
    flush_assert();
    if started {
        reschedule();
    }
}

/// @relation(SRS-STATE-002)
///
/// Stop the scheduler and return from [`vTaskStartScheduler`](vTaskStartScheduler).
///
/// # Examples
///
/// ```
/// oxide_rtos::vTaskEndScheduler();
/// assert_eq!(oxide_rtos::xTaskGetSchedulerState(), oxide_rtos::taskSCHEDULER_NOT_STARTED);
/// ```
#[no_mangle]
pub extern "C" fn vTaskEndScheduler() {
    let switch = with_kernel(|kernel| {
        if !kernel.running {
            return None;
        }
        kernel.running = false;
        let current = kernel.current;
        if current.is_null() || kernel.sched_sp == 0 {
            kernel.current = ptr::null_mut();
            return None;
        }
        let old = unsafe { &raw mut (*current).sp };
        let new = &raw mut kernel.sched_sp;
        kernel.current = ptr::null_mut();
        Some((old, new))
    });
    if let Some((old, new)) = switch {
        unsafe { port::switch(old, new) }
    }
}

/// @relation(SRS-KRN-003)
///
/// Suspend the scheduler without masking interrupts. Ticks that arrive are counted and applied on resume.
///
/// # Examples
///
/// ```
/// oxide_rtos::vTaskSuspendAll();
/// oxide_rtos::xTaskResumeAll();
/// ```
#[no_mangle]
pub extern "C" fn vTaskSuspendAll() {
    with_kernel(|kernel| {
        kernel.suspend = kernel.suspend.saturating_add(1);
    });
}

/// @relation(SRS-KRN-003)
///
/// Resume the scheduler. Pending ticks are applied when the nest count reaches 0.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::xTaskResumeAll(), oxide_rtos::pdFALSE);
/// ```
#[no_mangle]
pub extern "C" fn xTaskResumeAll() -> BaseType_t {
    let open = with_kernel(|kernel| {
        if kernel.suspend > 0 {
            kernel.suspend -= 1;
        }
        kernel.suspend == 0
    });
    if open {
        apply_pended();
    }
    let switch = with_kernel(|kernel| if open && kernel.preempt { kernel.plan() } else { None });
    report_overflow();
    if let Some((old, new)) = switch {
        // SAFETY: `plan` returned stack-pointer slots owned by the kernel or a live task.
        // The kernel borrow has ended.
        unsafe { port::switch(old, new) }
        pdTRUE
    } else {
        pdFALSE
    }
}

/// @relation(SRS-STATE-001)
/// @relation(SRS-STATE-006)
///
/// Return whether the scheduler is running, suspended, or not started.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::xTaskGetSchedulerState(), oxide_rtos::taskSCHEDULER_NOT_STARTED);
/// ```
#[no_mangle]
pub extern "C" fn xTaskGetSchedulerState() -> BaseType_t {
    with_kernel(|kernel| kernel.scheduler_state())
}

/// @relation(SRS-KRN-001)
///
/// Enter a nested critical section. Interrupts stay masked until the nest count returns to 0.
///
/// # Examples
///
/// ```
/// oxide_rtos::vTaskEnterCritical();
/// oxide_rtos::vTaskExitCritical();
/// ```
#[no_mangle]
pub extern "C" fn vTaskEnterCritical() {
    with_kernel(|kernel| {
        kernel.crit = kernel.crit.saturating_add(1);
        kernel.irq_masked = true;
    });
}

/// @relation(SRS-KRN-001)
///
/// Leave one nested critical section.
///
/// # Examples
///
/// ```
/// oxide_rtos::vTaskEnterCritical();
/// oxide_rtos::vTaskExitCritical();
/// assert_eq!(oxide_rtos::xTaskGetTickCount(), 0);
/// ```
#[no_mangle]
pub extern "C" fn vTaskExitCritical() {
    let open = with_kernel(|kernel| {
        if kernel.crit == 0 {
            return false;
        }
        kernel.crit -= 1;
        if kernel.crit == 0 {
            kernel.irq_masked = false;
        }
        kernel.crit == 0
    });
    if open {
        apply_pended();
        reschedule();
    }
}

/// @relation(SRS-KRN-002)
///
/// Mask interrupts. This call does not nest.
///
/// # Examples
///
/// ```
/// oxide_rtos::taskDISABLE_INTERRUPTS();
/// oxide_rtos::taskENABLE_INTERRUPTS();
/// ```
#[no_mangle]
pub extern "C" fn taskDISABLE_INTERRUPTS() {
    with_kernel(|kernel| kernel.irq_masked = true);
}

/// @relation(SRS-KRN-002)
///
/// Unmask interrupts and apply ticks that arrived while interrupts were masked.
///
/// # Examples
///
/// ```
/// oxide_rtos::taskDISABLE_INTERRUPTS();
/// oxide_rtos::taskENABLE_INTERRUPTS();
/// assert_eq!(oxide_rtos::xTaskGetTickCount(), 0);
/// ```
#[no_mangle]
pub extern "C" fn taskENABLE_INTERRUPTS() {
    with_kernel(|kernel| {
        if kernel.crit == 0 {
            kernel.irq_masked = false;
        }
    });
    apply_pended();
    reschedule();
}

/// @relation(SRS-TIME-007)
///
/// Record one tick. While the scheduler is suspended or interrupts are masked, the tick is pended.
///
/// # Examples
///
/// ```
/// oxide_rtos::xPortSysTickHandler();
/// assert_eq!(oxide_rtos::xTaskGetTickCount(), 0);
/// ```
#[no_mangle]
pub extern "C" fn xPortSysTickHandler() {
    let hooked = with_kernel(|kernel| {
        if !kernel.running {
            return false;
        }
        if kernel.suspend > 0 || kernel.irq_masked || kernel.crit > 0 {
            kernel.pended_ticks = kernel.pended_ticks.saturating_add(1);
            if kernel.irq_masked || kernel.crit > 0 {
                return false;
            }
            kernel.hooked_ticks = kernel.hooked_ticks.saturating_add(1);
            return true;
        }
        kernel.in_isr = true;
        kernel.advance_one_tick();
        kernel.in_isr = false;
        let due = kernel.tick_hook_due;
        kernel.tick_hook_due = false;
        due
    });
    if hooked && configUSE_TICK_HOOK != 0 {
        run_tick_hook();
    }
    reschedule();
}

/// @relation(SRS-KRN-008)
/// @relation(LLR-KRN-006-04)
///
/// Allocate memory from the kernel heap. The time does not grow with earlier allocations.
///
/// # Examples
///
/// ```
/// let ptr = oxide_rtos::pvPortMalloc(16);
/// assert!(!ptr.is_null());
/// oxide_rtos::vPortFree(ptr);
/// ```
#[no_mangle]
pub extern "C" fn pvPortMalloc(size: usize) -> *mut c_void {
    let ptr = with_kernel(|kernel| kernel.heap.alloc(size));
    if ptr.is_null() {
        malloc_failed();
    }
    ptr
}

/// @relation(SRS-KRN-008)
///
/// Return memory to the kernel heap.
///
/// # Examples
///
/// ```
/// let ptr = oxide_rtos::pvPortMalloc(16);
/// oxide_rtos::vPortFree(ptr);
/// ```
#[no_mangle]
pub extern "C" fn vPortFree(ptr: *mut c_void) {
    with_kernel(|kernel| kernel.heap.free(ptr));
}

/// @relation(SRS-KRN-008)
///
/// Return the number of free heap bytes.
///
/// # Examples
///
/// ```
/// assert!(oxide_rtos::xPortGetFreeHeapSize() > 0);
/// ```
#[no_mangle]
pub extern "C" fn xPortGetFreeHeapSize() -> usize {
    with_kernel(|kernel| kernel.heap.free_bytes())
}

/// @relation(SRS-KRN-008)
///
/// Return the smallest free-heap value seen since the kernel was reset.
///
/// # Examples
///
/// ```
/// assert!(oxide_rtos::xPortGetMinimumEverFreeHeapSize() > 0);
/// ```
#[no_mangle]
pub extern "C" fn xPortGetMinimumEverFreeHeapSize() -> usize {
    with_kernel(|kernel| kernel.heap.min_free())
}

#[cfg(feature = "default-hooks")]
/// @relation(LLR-KRN-006-02)
fn call_idle_hook() {
    crate::hooks::vApplicationIdleHook();
}
#[cfg(not(feature = "default-hooks"))]
/// @relation(LLR-KRN-006-02)
fn call_idle_hook() {
    unsafe { vApplicationIdleHook() }
}

#[cfg(feature = "default-hooks")]
/// @relation(LLR-KRN-006-03)
fn call_tick_hook() {
    crate::hooks::vApplicationTickHook();
}
#[cfg(not(feature = "default-hooks"))]
/// @relation(LLR-KRN-006-03)
fn call_tick_hook() {
    unsafe { vApplicationTickHook() }
}

#[cfg(feature = "default-hooks")]
/// @relation(LLR-KRN-006-04)
fn call_malloc_hook() {
    crate::hooks::vApplicationMallocFailedHook();
}
#[cfg(not(feature = "default-hooks"))]
/// @relation(LLR-KRN-006-04)
fn call_malloc_hook() {
    unsafe { vApplicationMallocFailedHook() }
}

#[cfg(feature = "default-hooks")]
/// @relation(LLR-KRN-006-05)
fn call_assert_hook() {
    crate::hooks::vApplicationAssertHook();
}
#[cfg(not(feature = "default-hooks"))]
/// @relation(LLR-KRN-006-05)
fn call_assert_hook() {
    unsafe { vApplicationAssertHook() }
}

#[cfg(feature = "default-hooks")]
/// @relation(LLR-KRN-006-01)
fn call_overflow_hook(task: TaskHandle_t, name: *mut c_char) {
    crate::hooks::vApplicationStackOverflowHook(task, name);
}
#[cfg(not(feature = "default-hooks"))]
/// @relation(LLR-KRN-006-01)
fn call_overflow_hook(task: TaskHandle_t, name: *mut c_char) {
    unsafe { vApplicationStackOverflowHook(task, name) }
}

#[cfg(feature = "default-hooks")]
/// @relation(SRS-KRN-004)
fn idle_memory() -> (*mut StaticTask_t, *mut StackType_t, u32) {
    let mut tcb = ptr::null_mut();
    let mut stack = ptr::null_mut();
    let mut words = 0;
    #[cfg(feature = "test-hooks")]
    if OMIT_IDLE_MEMORY.load(Ordering::SeqCst) {
        return (tcb, stack, words);
    }
    crate::hooks::vApplicationGetIdleTaskMemory(&mut tcb, &mut stack, &mut words);
    (tcb, stack, words)
}
#[cfg(not(feature = "default-hooks"))]
/// @relation(SRS-KRN-004)
fn idle_memory() -> (*mut StaticTask_t, *mut StackType_t, u32) {
    let mut tcb = ptr::null_mut();
    let mut stack = ptr::null_mut();
    let mut words = 0;
    unsafe { vApplicationGetIdleTaskMemory(&mut tcb, &mut stack, &mut words) }
    (tcb, stack, words)
}

#[cfg(feature = "default-hooks")]
/// @relation(SRS-KRN-005)
fn timer_memory() -> (*mut StaticTask_t, *mut StackType_t, u32) {
    let mut tcb = ptr::null_mut();
    let mut stack = ptr::null_mut();
    let mut words = 0;
    crate::hooks::vApplicationGetTimerTaskMemory(&mut tcb, &mut stack, &mut words);
    (tcb, stack, words)
}
#[cfg(not(feature = "default-hooks"))]
/// @relation(SRS-KRN-005)
fn timer_memory() -> (*mut StaticTask_t, *mut StackType_t, u32) {
    let mut tcb = ptr::null_mut();
    let mut stack = ptr::null_mut();
    let mut words = 0;
    unsafe { vApplicationGetTimerTaskMemory(&mut tcb, &mut stack, &mut words) }
    (tcb, stack, words)
}

#[cfg(not(feature = "default-hooks"))]
extern "C" {
    /// @relation(LLR-KRN-006-02)
    fn vApplicationIdleHook();
    /// @relation(LLR-KRN-006-03)
    fn vApplicationTickHook();
    /// @relation(LLR-KRN-006-04)
    fn vApplicationMallocFailedHook();
    /// @relation(LLR-KRN-006-05)
    fn vApplicationAssertHook();
    /// @relation(LLR-KRN-006-01)
    fn vApplicationStackOverflowHook(task: TaskHandle_t, name: *mut c_char);
    /// @relation(SRS-KRN-004)
    fn vApplicationGetIdleTaskMemory(tcb: *mut *mut StaticTask_t, stack: *mut *mut StackType_t, words: *mut u32);
    /// @relation(SRS-KRN-005)
    fn vApplicationGetTimerTaskMemory(tcb: *mut *mut StaticTask_t, stack: *mut *mut StackType_t, words: *mut u32);
}

/// Host verification controls. These functions are not part of the qualified configuration.
#[cfg(feature = "test-hooks")]
pub mod test_support {
    use super::*;

    /// Lock that serializes tests sharing one kernel.
    pub struct Guard;

    impl Drop for Guard {
        fn drop(&mut self) {
            with_kernel(Kernel::reset);
            PENDING_ASSERT.store(false, Ordering::SeqCst);
            OVERFLOW.store(ptr::null_mut(), Ordering::SeqCst);
            OMIT_IDLE_MEMORY.store(false, Ordering::SeqCst);
            LOCK.store(false, Ordering::SeqCst);
        }
    }

    static LOCK: AtomicBool = AtomicBool::new(false);

    /// Take exclusive use of the kernel and reset it.
    ///
    /// # Examples
    ///
    /// ```
    /// let _guard = oxide_rtos::test_lock();
    /// assert_eq!(oxide_rtos::xTaskGetTickCount(), 0);
    /// ```
    pub fn test_lock() -> Guard {
        while LOCK
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            core::hint::spin_loop();
        }
        with_kernel(Kernel::reset);
        Guard
    }

    /// Reset the kernel.
    ///
    /// # Examples
    ///
    /// ```
    /// oxide_rtos::oxide_test_reset();
    /// assert_eq!(oxide_rtos::uxTaskGetNumberOfTasks(), 0);
    /// ```
    pub fn oxide_test_reset() {
        with_kernel(Kernel::reset);
    }

    /// Choose preemptive or cooperative switching for the rest of this process.
    ///
    /// # Examples
    ///
    /// ```
    /// oxide_rtos::set_preemption(true);
    /// ```
    pub fn set_preemption(enabled: bool) {
        with_kernel(|kernel| kernel.preempt = enabled);
    }

    /// Choose whether equal-priority tasks rotate on a tick.
    ///
    /// # Examples
    ///
    /// ```
    /// oxide_rtos::set_time_slicing(true);
    /// ```
    pub fn set_time_slicing(enabled: bool) {
        with_kernel(|kernel| kernel.time_slice = enabled);
    }

    /// Choose whether an out-of-range priority calls the assert hook.
    ///
    /// # Examples
    ///
    /// ```
    /// oxide_rtos::set_asserts(true);
    /// ```
    pub fn set_asserts(enabled: bool) {
        with_kernel(|kernel| kernel.asserts = enabled);
    }

    /// Steps used by the last ready-task selection. The scheduler selection is one step.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(oxide_rtos::pick_steps(), 0);
    /// ```
    pub fn pick_steps() -> u32 {
        with_kernel(|kernel| kernel.pick_steps)
    }

    /// Steps used by the last tick. Expiry work is one step.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(oxide_rtos::tick_steps(), 0);
    /// ```
    pub fn tick_steps() -> u32 {
        with_kernel(|kernel| kernel.tick_steps)
    }

    /// Enter a simulated interrupt. FromISR calls are legal until the matching exit.
    ///
    /// # Examples
    ///
    /// ```
    /// oxide_rtos::vPortSimulateInterruptEnter();
    /// oxide_rtos::vPortSimulateInterruptExit();
    /// ```
    pub fn vPortSimulateInterruptEnter() {
        with_kernel(|kernel| {
            kernel.in_isr = true;
            if kernel.current.is_null() {
                kernel.isr_task = ptr::null_mut();
            } else {
                kernel.isr_task = kernel.current;
            }
        });
    }

    /// Leave a simulated interrupt and switch if a higher task was woken.
    ///
    /// # Examples
    ///
    /// ```
    /// oxide_rtos::vPortSimulateInterruptEnter();
    /// oxide_rtos::vPortSimulateInterruptExit();
    /// ```
    pub fn vPortSimulateInterruptExit() {
        with_kernel(|kernel| kernel.in_isr = false);
        reschedule();
    }

    /// @relation(SRS-STATE-002)
    ///
    /// Choose whether the host image omits the idle-task memory, as the alternate image of STD-STATE-002 does.
    ///
    /// # Examples
    ///
    /// ```
    /// let _guard = oxide_rtos::test_lock();
    /// oxide_rtos::omit_idle_task_memory(true);
    /// oxide_rtos::vTaskStartScheduler();
    /// assert_eq!(oxide_rtos::xTaskGetSchedulerState(), oxide_rtos::taskSCHEDULER_NOT_STARTED);
    /// ```
    pub fn omit_idle_task_memory(omit: bool) {
        OMIT_IDLE_MEMORY.store(omit, Ordering::SeqCst);
    }

    #[cfg(feature = "default-hooks")]
    pub use crate::hooks::{
        ASSERT_HITS, IDLE_HITS, IDLE_HOOK_TASK, MALLOC_FAIL_HITS, OVERFLOW_HITS, TICK_HITS, TICK_HOOK_TICK,
    };
}
