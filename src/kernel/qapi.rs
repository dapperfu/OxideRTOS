//! Queue and semaphore entry points.
//!
//! @relation(SRS-QUEUE-001)

use super::queue::{self, Queue, Step, Q_BINARY, Q_COUNT, Q_MUTEX, Q_QUEUE, Q_RECURSIVE};
use super::Kernel;
use crate::types::*;
use core::ffi::c_void;
use core::ptr;

/// @relation(SRS-QUEUE-006)
fn drive(mut step: impl FnMut(&mut Kernel) -> Step) -> BaseType_t {
    loop {
        let outcome = super::run::with_kernel(|kernel| step(kernel));
        super::run::flush_assert();
        match outcome {
            Step::Done(code) => {
                super::run::reschedule();
                return code;
            }
            Step::Blocked => super::run::reschedule(),
        }
    }
}

/// @relation(SRS-QUEUE-006)
///
/// Ticks left of the timeout the caller gave. The first step of a call notes its entry tick and
/// drops any wait result that an earlier call left on the task.
fn wait_left(kernel: &mut Kernel, entry: &mut Option<TickType_t>, wait: TickType_t) -> TickType_t {
    let Some(start) = *entry else {
        *entry = Some(kernel.tick);
        let task = kernel.current;
        if !task.is_null() && !kernel.in_isr {
            // SAFETY: `current` is the live running task.
            unsafe {
                (*task).timed_out = false;
                (*task).aborted = false;
            }
        }
        return wait;
    };
    if wait == portMAX_DELAY {
        wait
    } else {
        wait.saturating_sub(kernel.tick.wrapping_sub(start))
    }
}

/// @relation(SRS-QUEUE-001)
fn alloc_queue(kernel: &mut Kernel, length: usize, item: usize, kind: u8, initial: usize) -> *mut Queue {
    if length == 0 {
        return ptr::null_mut();
    }
    let place = kernel.heap.alloc(core::mem::size_of::<Queue>()).cast::<Queue>();
    let bytes = length.saturating_mul(item);
    let storage = if item == 0 {
        ptr::null_mut()
    } else {
        kernel.heap.alloc(bytes)
    };
    if place.is_null() || (item != 0 && storage.is_null()) {
        if !place.is_null() {
            kernel.heap.free(place.cast());
        }
        if !storage.is_null() {
            kernel.heap.free(storage);
        }
        return ptr::null_mut();
    }
    let queue = queue::make_queue(kernel, place, storage.cast(), length, item, kind, false);
    unsafe {
        (*queue).owned_q = true;
        (*queue).owned_buf = storage.cast();
        if kind == Q_COUNT {
            let initial = initial.min(length);
            (*queue).count = initial;
            (*queue).write_i = initial % length;
        }
    }
    queue
}

/// @relation(SRS-QUEUE-001)
///
/// Create a queue that copies `item` bytes. The queue starts empty.
///
/// # Examples
///
/// ```
/// let queue = oxide_rtos::xQueueCreate(2, 4);
/// assert!(!queue.is_null());
/// assert_eq!(oxide_rtos::uxQueueMessagesWaiting(queue), 0);
/// ```
#[no_mangle]
pub extern "C" fn xQueueCreate(length: UBaseType_t, item: UBaseType_t) -> QueueHandle_t {
    let handle: QueueHandle_t =
        super::run::with_kernel(|kernel| alloc_queue(kernel, length as usize, item as usize, Q_QUEUE, 0).cast());
    if handle.is_null() {
        super::run::malloc_failed();
    }
    handle
}

/// @relation(SRS-QUEUE-001)
///
/// Create a queue in caller storage.
///
/// # Examples
///
/// ```
/// use oxide_rtos::StaticQueue_t;
/// let mut storage = StaticQueue_t { bytes: [0; 768] };
/// let mut buf = [0u8; 8];
/// let queue = oxide_rtos::xQueueCreateStatic(2, 4, buf.as_mut_ptr(), &mut storage);
/// assert!(!queue.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xQueueCreateStatic(
    length: UBaseType_t,
    item: UBaseType_t,
    storage: *mut u8,
    object: *mut StaticQueue_t,
) -> QueueHandle_t {
    if object.is_null() || length == 0 || (item != 0 && storage.is_null()) || (item == 0 && !storage.is_null()) {
        return ptr::null_mut();
    }
    super::run::with_kernel(|kernel| {
        let queue = queue::make_queue(
            kernel,
            object.cast(),
            storage,
            length as usize,
            item as usize,
            Q_QUEUE,
            true,
        );
        queue.cast()
    })
}

/// @relation(LLR-QUEUE-003-01)
/// @relation(LLR-QUEUE-003-02)
/// @relation(SRS-QUEUE-004)
/// @relation(SRS-QUEUE-006)
///
/// Copy an item into a queue. `position` is back, front, or overwrite.
///
/// # Examples
///
/// ```
/// let queue = oxide_rtos::xQueueCreate(1, 4);
/// let item = 7u32;
/// assert_eq!(oxide_rtos::xQueueGenericSend(queue, &item as *const _ as *const _, 0, oxide_rtos::queueSEND_TO_BACK), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xQueueGenericSend(
    queue: QueueHandle_t,
    item: *const c_void,
    wait: TickType_t,
    position: BaseType_t,
) -> BaseType_t {
    let mut entry = None;
    drive(|kernel| {
        let left = wait_left(kernel, &mut entry, wait);
        queue::queue_send_step(kernel, queue.cast(), item, left, position)
    })
}

/// @relation(LLR-QUEUE-003-01)
///
/// Copy an item to the back of a queue.
///
/// # Examples
///
/// ```
/// let queue = oxide_rtos::xQueueCreate(1, 4);
/// let item = 1u32;
/// assert_eq!(oxide_rtos::xQueueSend(queue, &item as *const _ as *const _, 0), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xQueueSend(queue: QueueHandle_t, item: *const c_void, wait: TickType_t) -> BaseType_t {
    xQueueGenericSend(queue, item, wait, queueSEND_TO_BACK)
}

/// @relation(LLR-QUEUE-003-01)
///
/// Copy an item to the back of a queue. This is the same operation as `xQueueSend`.
///
/// # Examples
///
/// ```
/// let queue = oxide_rtos::xQueueCreate(1, 4);
/// let item = 1u32;
/// assert_eq!(oxide_rtos::xQueueSendToBack(queue, &item as *const _ as *const _, 0), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xQueueSendToBack(queue: QueueHandle_t, item: *const c_void, wait: TickType_t) -> BaseType_t {
    xQueueGenericSend(queue, item, wait, queueSEND_TO_BACK)
}

/// @relation(LLR-QUEUE-003-02)
///
/// Copy an item so it is received next.
///
/// # Examples
///
/// ```
/// let queue = oxide_rtos::xQueueCreate(1, 4);
/// let item = 2u32;
/// assert_eq!(oxide_rtos::xQueueSendToFront(queue, &item as *const _ as *const _, 0), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xQueueSendToFront(queue: QueueHandle_t, item: *const c_void, wait: TickType_t) -> BaseType_t {
    xQueueGenericSend(queue, item, wait, queueSEND_TO_FRONT)
}

/// @relation(SRS-QUEUE-004)
///
/// Replace the item of a one-slot queue.
///
/// # Examples
///
/// ```
/// let queue = oxide_rtos::xQueueCreate(1, 4);
/// let item = 3u32;
/// assert_eq!(oxide_rtos::xQueueOverwrite(queue, &item as *const _ as *const _), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xQueueOverwrite(queue: QueueHandle_t, item: *const c_void) -> BaseType_t {
    xQueueGenericSend(queue, item, 0, queueOVERWRITE)
}

/// @relation(LLR-QUEUE-005-01)
/// @relation(SRS-QUEUE-006)
///
/// Copy the oldest item out of a queue.
///
/// # Examples
///
/// ```
/// let queue = oxide_rtos::xQueueCreate(1, 4);
/// let item = 9u32;
/// oxide_rtos::xQueueSend(queue, &item as *const _ as *const _, 0);
/// let mut out = 0u32;
/// assert_eq!(oxide_rtos::xQueueReceive(queue, &mut out as *mut _ as *mut _, 0), oxide_rtos::pdPASS);
/// assert_eq!(out, 9);
/// ```
#[no_mangle]
pub extern "C" fn xQueueReceive(queue: QueueHandle_t, item: *mut c_void, wait: TickType_t) -> BaseType_t {
    let mut entry = None;
    drive(|kernel| {
        let left = wait_left(kernel, &mut entry, wait);
        queue::queue_recv_step(kernel, queue.cast(), item, left, false)
    })
}

/// @relation(LLR-QUEUE-005-02)
/// @relation(SRS-QUEUE-006)
///
/// Copy the oldest item and leave it in the queue.
///
/// # Examples
///
/// ```
/// let queue = oxide_rtos::xQueueCreate(1, 4);
/// let item = 4u32;
/// oxide_rtos::xQueueSend(queue, &item as *const _ as *const _, 0);
/// let mut out = 0u32;
/// assert_eq!(oxide_rtos::xQueuePeek(queue, &mut out as *mut _ as *mut _, 0), oxide_rtos::pdPASS);
/// assert_eq!(oxide_rtos::uxQueueMessagesWaiting(queue), 1);
/// ```
#[no_mangle]
pub extern "C" fn xQueuePeek(queue: QueueHandle_t, item: *mut c_void, wait: TickType_t) -> BaseType_t {
    let mut entry = None;
    drive(|kernel| {
        let left = wait_left(kernel, &mut entry, wait);
        queue::queue_recv_step(kernel, queue.cast(), item, left, true)
    })
}

/// @relation(SRS-STATE-004)
/// @relation(SRS-QUEUE-002)
fn from_isr(
    send: bool,
    queue: QueueHandle_t,
    item: *mut c_void,
    position: BaseType_t,
    woken: *mut BaseType_t,
) -> BaseType_t {
    let (code, higher) = super::run::with_kernel(|kernel| {
        if !kernel.in_isr {
            kernel.asserts_fire();
            return (errQUEUE_FULL, false);
        }
        let pending = kernel.yield_pending;
        kernel.yield_pending = false;
        let step = if send {
            queue::queue_send_step(kernel, queue.cast(), item, 0, position)
        } else {
            queue::queue_recv_step(kernel, queue.cast(), item, 0, false)
        };
        let code = match step {
            Step::Done(code) => code,
            Step::Blocked => errQUEUE_FULL,
        };
        let higher = kernel.yield_pending;
        kernel.yield_pending = pending || higher;
        (code, higher)
    });
    super::run::flush_assert();
    if !woken.is_null() && higher {
        unsafe {
            *woken = pdTRUE;
        }
    }
    code
}

/// @relation(SRS-QUEUE-002)
///
/// Send from interrupt context. This does not block.
///
/// # Examples
///
/// ```
/// let queue = oxide_rtos::xQueueCreate(1, 4);
/// let item = 1u32;
/// let mut woken = 0;
/// assert_eq!(oxide_rtos::xQueueGenericSendFromISR(queue, &item as *const _ as *const _, &mut woken, oxide_rtos::queueSEND_TO_BACK), oxide_rtos::errQUEUE_FULL);
/// ```
#[no_mangle]
pub extern "C" fn xQueueGenericSendFromISR(
    queue: QueueHandle_t,
    item: *const c_void,
    woken: *mut BaseType_t,
    position: BaseType_t,
) -> BaseType_t {
    from_isr(true, queue, item as *mut c_void, position, woken)
}

/// @relation(SRS-QUEUE-002)
///
/// Receive from interrupt context. This does not block.
///
/// # Examples
///
/// ```
/// let queue = oxide_rtos::xQueueCreate(1, 4);
/// let mut out = 0u32;
/// let mut woken = 0;
/// assert_eq!(oxide_rtos::xQueueReceiveFromISR(queue, &mut out as *mut _ as *mut _, &mut woken), oxide_rtos::errQUEUE_EMPTY);
/// ```
#[no_mangle]
pub extern "C" fn xQueueReceiveFromISR(queue: QueueHandle_t, item: *mut c_void, woken: *mut BaseType_t) -> BaseType_t {
    from_isr(false, queue, item, queueSEND_TO_BACK, woken)
}

/// @relation(LLR-QUEUE-007-01)
///
/// Return the number of items stored in the queue.
///
/// # Examples
///
/// ```
/// let queue = oxide_rtos::xQueueCreate(2, 4);
/// assert_eq!(oxide_rtos::uxQueueMessagesWaiting(queue), 0);
/// ```
#[no_mangle]
pub extern "C" fn uxQueueMessagesWaiting(queue: QueueHandle_t) -> UBaseType_t {
    super::run::with_kernel(|_| {
        let queue = queue.cast::<Queue>();
        if queue.is_null() {
            0
        } else {
            unsafe { (*queue).count as UBaseType_t }
        }
    })
}

/// @relation(LLR-QUEUE-007-02)
///
/// Return how many more items the queue can store.
///
/// # Examples
///
/// ```
/// let queue = oxide_rtos::xQueueCreate(2, 4);
/// assert_eq!(oxide_rtos::uxQueueSpacesAvailable(queue), 2);
/// ```
#[no_mangle]
pub extern "C" fn uxQueueSpacesAvailable(queue: QueueHandle_t) -> UBaseType_t {
    super::run::with_kernel(|_| {
        let queue = queue.cast::<Queue>();
        if queue.is_null() {
            0
        } else {
            unsafe { (*queue).length.saturating_sub((*queue).count) as UBaseType_t }
        }
    })
}

/// @relation(SRS-QUEUE-007)
///
/// Discard every stored item.
///
/// # Examples
///
/// ```
/// let queue = oxide_rtos::xQueueCreate(1, 4);
/// let item = 1u32;
/// oxide_rtos::xQueueSend(queue, &item as *const _ as *const _, 0);
/// assert_eq!(oxide_rtos::xQueueReset(queue), oxide_rtos::pdPASS);
/// assert_eq!(oxide_rtos::uxQueueMessagesWaiting(queue), 0);
/// ```
#[no_mangle]
pub extern "C" fn xQueueReset(queue: QueueHandle_t) -> BaseType_t {
    super::run::with_kernel(|kernel| {
        let queue = queue.cast::<Queue>();
        if queue.is_null() {
            return pdFAIL;
        }
        unsafe {
            (*queue).count = 0;
            (*queue).read_i = 0;
            (*queue).write_i = 0;
            (*queue).set_posted = false;
            for prio in 0..(*queue).send_head.len() {
                let mut task = (*queue).send_head[prio];
                (*queue).send_head[prio] = ptr::null_mut();
                (*queue).send_tail[prio] = ptr::null_mut();
                while !task.is_null() {
                    let next = (*task).wait_next;
                    (*task).wait_q = ptr::null_mut();
                    (*task).wait_next = ptr::null_mut();
                    (*task).wait_prev = ptr::null_mut();
                    kernel.wake_task(task, true);
                    task = next;
                }
            }
            (*queue).send_bmp = 0;
        }
        pdPASS
    })
}

/// @relation(SRS-QUEUE-008)
///
/// Delete a queue and wake tasks blocked on it.
///
/// # Examples
///
/// ```
/// let queue = oxide_rtos::xQueueCreate(1, 4);
/// oxide_rtos::vQueueDelete(queue);
/// ```
#[no_mangle]
pub extern "C" fn vQueueDelete(queue: QueueHandle_t) {
    super::run::with_kernel(|kernel| {
        let queue = queue.cast::<Queue>();
        if queue.is_null() || unsafe { !(*queue).live } {
            return;
        }
        unsafe {
            (*queue).live = false;
            (*queue).count = (*queue).length;
            for prio in 0..(*queue).recv_head.len() {
                let mut task = (*queue).recv_head[prio];
                while !task.is_null() {
                    let next = (*task).wait_next;
                    (*task).wait_q = ptr::null_mut();
                    (*task).wait_next = ptr::null_mut();
                    (*task).wait_prev = ptr::null_mut();
                    kernel.wake_task(task, false);
                    task = next;
                }
                (*queue).recv_head[prio] = ptr::null_mut();
                (*queue).recv_tail[prio] = ptr::null_mut();
                let mut task = (*queue).send_head[prio];
                while !task.is_null() {
                    let next = (*task).wait_next;
                    (*task).wait_q = ptr::null_mut();
                    (*task).wait_next = ptr::null_mut();
                    (*task).wait_prev = ptr::null_mut();
                    kernel.wake_task(task, false);
                    task = next;
                }
                (*queue).send_head[prio] = ptr::null_mut();
            }
            if (*queue).owned_q {
                if !(*queue).owned_buf.is_null() {
                    kernel.heap.free((*queue).owned_buf.cast());
                }
                kernel.heap.free(queue.cast());
            }
        }
    });
    super::run::reschedule();
}

/// @relation(SRS-QUEUE-009)
///
/// Create a queue set that receives member handles.
///
/// # Examples
///
/// ```
/// let set = oxide_rtos::xQueueCreateSet(2);
/// assert!(!set.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xQueueCreateSet(length: UBaseType_t) -> QueueHandle_t {
    let handle: QueueHandle_t = super::run::with_kernel(|kernel| {
        let queue = alloc_queue(kernel, length as usize, core::mem::size_of::<*mut c_void>(), Q_QUEUE, 0);
        if !queue.is_null() {
            unsafe {
                (*queue).is_set = true;
            }
        }
        queue.cast()
    });
    if handle.is_null() {
        super::run::malloc_failed();
    }
    handle
}

/// @relation(SRS-QUEUE-009)
///
/// Add an empty queue to a set.
///
/// # Examples
///
/// ```
/// let set = oxide_rtos::xQueueCreateSet(1);
/// let queue = oxide_rtos::xQueueCreate(1, 4);
/// assert_eq!(oxide_rtos::xQueueAddToSet(queue, set), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xQueueAddToSet(member: QueueHandle_t, set: QueueHandle_t) -> BaseType_t {
    super::run::with_kernel(|_| {
        let member = member.cast::<Queue>();
        let set = set.cast::<Queue>();
        if member.is_null()
            || set.is_null()
            || unsafe { !(*set).is_set || (*member).count != 0 || !(*member).set.is_null() }
        {
            return pdFAIL;
        }
        unsafe {
            (*member).set = set;
        }
        pdPASS
    })
}

/// @relation(SRS-QUEUE-009)
///
/// Remove an empty member from a set.
///
/// # Examples
///
/// ```
/// let set = oxide_rtos::xQueueCreateSet(1);
/// let queue = oxide_rtos::xQueueCreate(1, 4);
/// oxide_rtos::xQueueAddToSet(queue, set);
/// assert_eq!(oxide_rtos::xQueueRemoveFromSet(queue, set), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xQueueRemoveFromSet(member: QueueHandle_t, set: QueueHandle_t) -> BaseType_t {
    super::run::with_kernel(|_| {
        let member = member.cast::<Queue>();
        let set = set.cast::<Queue>();
        if member.is_null() || unsafe { (*member).set != set || (*member).count != 0 || (*member).set_posted } {
            return pdFAIL;
        }
        unsafe {
            (*member).set = ptr::null_mut();
        }
        pdPASS
    })
}

/// @relation(SRS-QUEUE-009)
///
/// Receive the handle of a member that gained data.
///
/// # Examples
///
/// ```
/// let set = oxide_rtos::xQueueCreateSet(1);
/// let mut member = core::ptr::null_mut();
/// assert_eq!(oxide_rtos::xQueueSelectFromSet(set, &mut member, 0), oxide_rtos::pdFAIL);
/// ```
#[no_mangle]
pub extern "C" fn xQueueSelectFromSet(set: QueueHandle_t, member: *mut QueueHandle_t, wait: TickType_t) -> BaseType_t {
    xQueueReceive(set, member.cast(), wait)
}

/// @relation(LLR-SEM-001-01)
/// @relation(LLR-SEM-001-03)
/// @relation(LLR-SEM-001-05)
/// @relation(LLR-SEM-001-07)
fn make_sem(length: usize, initial: usize, kind: u8) -> QueueHandle_t {
    let handle: SemaphoreHandle_t =
        super::run::with_kernel(|kernel| alloc_queue(kernel, length, 0, kind, initial).cast());
    if handle.is_null() {
        super::run::malloc_failed();
    }
    handle
}

/// @relation(LLR-SEM-001-01)
/// @relation(SRS-SEM-002)
///
/// Create a binary semaphore. It is empty until a give.
///
/// # Examples
///
/// ```
/// let sem = oxide_rtos::xSemaphoreCreateBinary();
/// assert!(!sem.is_null());
/// assert_eq!(oxide_rtos::xSemaphoreTake(sem, 0), oxide_rtos::pdFAIL);
/// ```
#[no_mangle]
pub extern "C" fn xSemaphoreCreateBinary() -> SemaphoreHandle_t {
    make_sem(1, 0, Q_BINARY)
}

/// @relation(LLR-SEM-001-02)
///
/// Create a binary semaphore in caller storage.
///
/// # Examples
///
/// ```
/// use oxide_rtos::StaticQueue_t;
/// let mut storage = StaticQueue_t { bytes: [0; 768] };
/// let sem = oxide_rtos::xSemaphoreCreateBinaryStatic(&mut storage);
/// assert!(!sem.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xSemaphoreCreateBinaryStatic(storage: *mut StaticQueue_t) -> SemaphoreHandle_t {
    if storage.is_null() {
        return ptr::null_mut();
    }
    super::run::with_kernel(|kernel| {
        queue::make_queue(kernel, storage.cast(), ptr::null_mut(), 1, 0, Q_BINARY, true).cast()
    })
}

/// @relation(LLR-SEM-001-03)
/// @relation(SRS-SEM-004)
///
/// Create a counting semaphore.
///
/// # Examples
///
/// ```
/// let sem = oxide_rtos::xSemaphoreCreateCounting(2, 1);
/// assert_eq!(oxide_rtos::xSemaphoreTake(sem, 0), oxide_rtos::pdPASS);
/// assert_eq!(oxide_rtos::xSemaphoreTake(sem, 0), oxide_rtos::pdFAIL);
/// ```
#[no_mangle]
pub extern "C" fn xSemaphoreCreateCounting(max: UBaseType_t, initial: UBaseType_t) -> SemaphoreHandle_t {
    if max == 0 || initial > max {
        return ptr::null_mut();
    }
    make_sem(max as usize, initial as usize, Q_COUNT)
}

/// @relation(LLR-SEM-001-04)
/// @relation(SRS-SEM-004)
///
/// Create a counting semaphore in caller storage.
///
/// # Examples
///
/// ```
/// use oxide_rtos::StaticQueue_t;
/// let mut storage = StaticQueue_t { bytes: [0; 768] };
/// let sem = oxide_rtos::xSemaphoreCreateCountingStatic(1, 0, &mut storage);
/// assert!(!sem.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xSemaphoreCreateCountingStatic(
    max: UBaseType_t,
    initial: UBaseType_t,
    storage: *mut StaticQueue_t,
) -> SemaphoreHandle_t {
    if storage.is_null() || max == 0 || initial > max {
        return ptr::null_mut();
    }
    super::run::with_kernel(|kernel| {
        let queue = queue::make_queue(kernel, storage.cast(), ptr::null_mut(), max as usize, 0, Q_COUNT, true);
        unsafe {
            (*queue).count = initial as usize;
            (*queue).write_i = (*queue).count % (*queue).length;
        }
        queue.cast()
    })
}

/// @relation(LLR-SEM-001-05)
///
/// Create a mutex. It starts available.
///
/// # Examples
///
/// ```
/// let mutex = oxide_rtos::xSemaphoreCreateMutex();
/// assert!(!mutex.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xSemaphoreCreateMutex() -> SemaphoreHandle_t {
    make_sem(1, 1, Q_MUTEX)
}

/// @relation(LLR-SEM-001-06)
///
/// Create a mutex in caller storage.
///
/// # Examples
///
/// ```
/// use oxide_rtos::StaticQueue_t;
/// let mut storage = StaticQueue_t { bytes: [0; 768] };
/// let mutex = oxide_rtos::xSemaphoreCreateMutexStatic(&mut storage);
/// assert!(!mutex.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xSemaphoreCreateMutexStatic(storage: *mut StaticQueue_t) -> SemaphoreHandle_t {
    if storage.is_null() {
        return ptr::null_mut();
    }
    super::run::with_kernel(|kernel| {
        queue::make_queue(kernel, storage.cast(), ptr::null_mut(), 1, 0, Q_MUTEX, true).cast()
    })
}

/// @relation(LLR-SEM-001-07)
///
/// Create a recursive mutex.
///
/// # Examples
///
/// ```
/// let mutex = oxide_rtos::xSemaphoreCreateRecursiveMutex();
/// assert!(!mutex.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xSemaphoreCreateRecursiveMutex() -> SemaphoreHandle_t {
    make_sem(1, 1, Q_RECURSIVE)
}

/// @relation(LLR-SEM-001-08)
///
/// Create a recursive mutex in caller storage.
///
/// # Examples
///
/// ```
/// use oxide_rtos::StaticQueue_t;
/// let mut storage = StaticQueue_t { bytes: [0; 768] };
/// let mutex = oxide_rtos::xSemaphoreCreateRecursiveMutexStatic(&mut storage);
/// assert!(!mutex.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xSemaphoreCreateRecursiveMutexStatic(storage: *mut StaticQueue_t) -> SemaphoreHandle_t {
    if storage.is_null() {
        return ptr::null_mut();
    }
    super::run::with_kernel(|kernel| {
        queue::make_queue(kernel, storage.cast(), ptr::null_mut(), 1, 0, Q_RECURSIVE, true).cast()
    })
}

/// @relation(SRS-SEM-003)
///
/// Take a semaphore or mutex.
///
/// # Examples
///
/// ```
/// let sem = oxide_rtos::xSemaphoreCreateBinary();
/// oxide_rtos::xSemaphoreGive(sem);
/// assert_eq!(oxide_rtos::xSemaphoreTake(sem, 0), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xSemaphoreTake(sem: SemaphoreHandle_t, wait: TickType_t) -> BaseType_t {
    super::run::with_kernel(|kernel| {
        if kernel.task_context() {
            // SAFETY: in task context `current` is the live calling task. A wake result left
            // by an earlier blocking call must not decide this take.
            unsafe {
                (*kernel.current).event_ok = false;
                (*kernel.current).timed_out = false;
            }
        }
    });
    xQueueReceive(sem, ptr::null_mut(), wait)
}

/// @relation(SRS-SEM-003)
///
/// Give a semaphore or mutex.
///
/// # Examples
///
/// ```
/// let sem = oxide_rtos::xSemaphoreCreateBinary();
/// assert_eq!(oxide_rtos::xSemaphoreGive(sem), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xSemaphoreGive(sem: SemaphoreHandle_t) -> BaseType_t {
    xQueueGenericSend(sem, ptr::null(), 0, queueSEND_TO_BACK)
}

/// @relation(SRS-SEM-006)
///
/// Take a recursive mutex. The holder may take it again.
///
/// # Examples
///
/// ```
/// let mutex = oxide_rtos::xSemaphoreCreateRecursiveMutex();
/// assert!(!mutex.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xSemaphoreTakeRecursive(mutex: SemaphoreHandle_t, wait: TickType_t) -> BaseType_t {
    xSemaphoreTake(mutex, wait)
}

/// @relation(SRS-SEM-006)
///
/// Give one nested take of a recursive mutex.
///
/// # Examples
///
/// ```
/// let mutex = oxide_rtos::xSemaphoreCreateRecursiveMutex();
/// assert_eq!(oxide_rtos::xSemaphoreGiveRecursive(mutex), oxide_rtos::pdFAIL);
/// ```
#[no_mangle]
pub extern "C" fn xSemaphoreGiveRecursive(mutex: SemaphoreHandle_t) -> BaseType_t {
    xSemaphoreGive(mutex)
}

/// @relation(SRS-SEM-005)
///
/// Give a semaphore from interrupt context. A mutex cannot be given from an interrupt.
///
/// # Examples
///
/// ```
/// let sem = oxide_rtos::xSemaphoreCreateBinary();
/// let mut woken = 0;
/// assert_eq!(oxide_rtos::xSemaphoreGiveFromISR(sem, &mut woken), oxide_rtos::errQUEUE_FULL);
/// ```
#[no_mangle]
pub extern "C" fn xSemaphoreGiveFromISR(sem: SemaphoreHandle_t, woken: *mut BaseType_t) -> BaseType_t {
    let queue = sem.cast::<Queue>();
    if !queue.is_null() && unsafe { (*queue).kind == Q_MUTEX || (*queue).kind == Q_RECURSIVE } {
        super::run::with_kernel(Kernel::asserts_fire);
        super::run::flush_assert();
        return pdFAIL;
    }
    xQueueGenericSendFromISR(sem, ptr::null(), woken, queueSEND_TO_BACK)
}
