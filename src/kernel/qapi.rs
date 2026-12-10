//! Queue and semaphore entry points.
//!
//! @relation(SRS-QUEUE-001)

use super::queue::{self, Queue, Step, Q_BINARY, Q_COUNT, Q_MUTEX, Q_QUEUE, Q_RECURSIVE};
use super::Kernel;
use crate::types::*;
use core::ffi::c_void;
use core::ptr;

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

/// @relation(SRS-QUEUE-002)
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
    // @relation(SRS-QUEUE-001)
    // Storage is required for a non-zero item size and refused for a zero item size.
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

/// @relation(SRS-QUEUE-003)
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
    drive(|kernel| queue::queue_send_step(kernel, queue.cast(), item, wait, position))
}

/// @relation(SRS-QUEUE-003)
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
/// Copy an item to the back of a queue, as [`xQueueSend`] does.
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

/// @relation(SRS-QUEUE-003)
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

/// @relation(SRS-QUEUE-005)
/// @relation(LLR-QUEUE-005-01)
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
    drive(|kernel| queue::queue_recv_step(kernel, queue.cast(), item, wait, false))
}

/// @relation(SRS-QUEUE-005)
/// @relation(LLR-QUEUE-005-02)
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
    drive(|kernel| queue::queue_recv_step(kernel, queue.cast(), item, wait, true))
}

fn from_isr(
    send: bool,
    queue: QueueHandle_t,
    item: *mut c_void,
    position: BaseType_t,
    woken: *mut BaseType_t,
) -> BaseType_t {
    let (code, higher) = super::run::with_kernel(|kernel| {
        // @relation(SRS-STATE-004)
        if !kernel.in_isr {
            kernel.asserts_fire();
            return (errQUEUE_FULL, false);
        }
        let step = if send {
            queue::queue_send_step(kernel, queue.cast(), item, 0, position)
        } else {
            queue::queue_recv_step(kernel, queue.cast(), item, 0, false)
        };
        let code = match step {
            Step::Done(code) => code,
            Step::Blocked => errQUEUE_FULL,
        };
        (code, kernel.yield_pending)
    });
    super::run::flush_assert();
    if !woken.is_null() && higher {
        unsafe {
            *woken = pdTRUE;
        }
    }
    code
}

/// @relation(SRS-QUEUE-003)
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

/// @relation(SRS-QUEUE-005)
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

/// @relation(SRS-QUEUE-006)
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

/// @relation(SRS-QUEUE-006)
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
/// @relation(LLR-QUEUE-008-01)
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
    let code = super::run::with_kernel(|kernel| {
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
    });
    // @relation(SRS-TIME-001)
    // A higher-priority sender the reset readies runs before the reset returns.
    super::run::reschedule();
    code
}

/// @relation(SRS-QUEUE-008)
/// @relation(LLR-QUEUE-008-02)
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
/// Return the handle of a member that gained data, or null when none is
/// selected before the wait ends or the handle is not a queue set.
///
/// # Examples
///
/// ```
/// let set = oxide_rtos::xQueueCreateSet(1);
/// assert!(oxide_rtos::xQueueSelectFromSet(set, 0).is_null());
/// ```
#[no_mangle]
pub extern "C" fn xQueueSelectFromSet(set: QueueHandle_t, wait: TickType_t) -> QueueHandle_t {
    let queue: *mut queue::Queue = set.cast();
    if queue.is_null() || !super::run::with_kernel(|_| unsafe { (*queue).live && (*queue).is_set }) {
        return ptr::null_mut();
    }
    let mut member: QueueHandle_t = ptr::null_mut();
    if xQueueReceive(set, (&mut member as *mut QueueHandle_t).cast(), wait) == pdPASS {
        member
    } else {
        ptr::null_mut()
    }
}

fn make_sem(length: usize, initial: usize, kind: u8) -> QueueHandle_t {
    let handle: SemaphoreHandle_t =
        super::run::with_kernel(|kernel| alloc_queue(kernel, length, 0, kind, initial).cast());
    if handle.is_null() {
        super::run::malloc_failed();
    }
    handle
}

/// @relation(SRS-SEM-001)
/// @relation(LLR-SEM-001-01)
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

/// @relation(SRS-SEM-001)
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

/// @relation(SRS-SEM-002)
/// @relation(LLR-SEM-001-03)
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

/// @relation(SRS-SEM-002)
/// @relation(LLR-SEM-001-04)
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

/// @relation(SRS-SEM-003)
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

/// @relation(SRS-SEM-003)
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

/// @relation(SRS-SEM-004)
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

/// @relation(SRS-SEM-004)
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

/// @relation(SRS-SEM-005)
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
    xQueueReceive(sem, ptr::null_mut(), wait)
}

/// @relation(SRS-SEM-005)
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

/// @relation(SRS-SEM-004)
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

/// @relation(SRS-SEM-004)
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

/// @relation(SRS-SEM-006)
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

/// @relation(IRS-API-004)
///
/// Queue type codes the reference passes to its generic queue services.
const TYPE_COUNTING: u8 = 2;
const TYPE_RECURSIVE: u8 = 4;

/// @relation(IRS-API-004)
///
/// Create a queue on the heap with a reference queue type code. A counting
/// semaphore type starts at 0, as the reference generic create does. Other
/// types create a plain queue; mutex set-up is done by [`xQueueCreateMutex`].
///
/// # Examples
///
/// ```
/// let queue = oxide_rtos::xQueueGenericCreate(2, 4, 0);
/// assert!(!queue.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xQueueGenericCreate(length: UBaseType_t, item: UBaseType_t, kind: u8) -> QueueHandle_t {
    let class = if kind == TYPE_COUNTING { Q_COUNT } else { Q_QUEUE };
    let handle: QueueHandle_t =
        super::run::with_kernel(|kernel| alloc_queue(kernel, length as usize, item as usize, class, 0).cast());
    if handle.is_null() {
        super::run::malloc_failed();
    }
    handle
}

/// @relation(IRS-API-004)
///
/// Create a queue in caller storage with a reference queue type code. The
/// storage rules match [`xQueueCreateStatic`].
///
/// # Examples
///
/// ```
/// let mut object = oxide_rtos::StaticQueue_t { bytes: [0; 768] };
/// let queue = oxide_rtos::xQueueGenericCreateStatic(2, 0, core::ptr::null_mut(), &mut object, 0);
/// assert!(!queue.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xQueueGenericCreateStatic(
    length: UBaseType_t,
    item: UBaseType_t,
    storage: *mut u8,
    object: *mut StaticQueue_t,
    kind: u8,
) -> QueueHandle_t {
    let queue = xQueueCreateStatic(length, item, storage, object);
    if !queue.is_null() && kind == TYPE_COUNTING {
        super::run::with_kernel(|_| unsafe { (*queue.cast::<Queue>()).kind = Q_COUNT });
    }
    queue
}

/// @relation(IRS-API-004)
///
/// Create a mutex on the heap. The recursive mutex type creates a recursive mutex.
///
/// # Examples
///
/// ```
/// assert!(!oxide_rtos::xQueueCreateMutex(1).is_null());
/// ```
#[no_mangle]
pub extern "C" fn xQueueCreateMutex(kind: u8) -> QueueHandle_t {
    if kind == TYPE_RECURSIVE {
        xSemaphoreCreateRecursiveMutex()
    } else {
        xSemaphoreCreateMutex()
    }
}

/// @relation(IRS-API-004)
///
/// Create a mutex in caller storage. The recursive mutex type creates a recursive mutex.
///
/// # Examples
///
/// ```
/// let mut object = oxide_rtos::StaticQueue_t { bytes: [0; 768] };
/// assert!(!oxide_rtos::xQueueCreateMutexStatic(1, &mut object).is_null());
/// ```
#[no_mangle]
pub extern "C" fn xQueueCreateMutexStatic(kind: u8, object: *mut StaticQueue_t) -> QueueHandle_t {
    if kind == TYPE_RECURSIVE {
        xSemaphoreCreateRecursiveMutexStatic(object)
    } else {
        xSemaphoreCreateMutexStatic(object)
    }
}

/// @relation(IRS-API-004)
///
/// Create a counting semaphore on the heap.
///
/// # Examples
///
/// ```
/// assert!(!oxide_rtos::xQueueCreateCountingSemaphore(3, 1).is_null());
/// ```
#[no_mangle]
pub extern "C" fn xQueueCreateCountingSemaphore(max: UBaseType_t, initial: UBaseType_t) -> QueueHandle_t {
    xSemaphoreCreateCounting(max, initial)
}

/// @relation(IRS-API-004)
///
/// Create a counting semaphore in caller storage.
///
/// # Examples
///
/// ```
/// let mut object = oxide_rtos::StaticQueue_t { bytes: [0; 768] };
/// assert!(!oxide_rtos::xQueueCreateCountingSemaphoreStatic(3, 1, &mut object).is_null());
/// ```
#[no_mangle]
pub extern "C" fn xQueueCreateCountingSemaphoreStatic(
    max: UBaseType_t,
    initial: UBaseType_t,
    object: *mut StaticQueue_t,
) -> QueueHandle_t {
    xSemaphoreCreateCountingStatic(max, initial, object)
}

/// @relation(IRS-API-004)
///
/// Create a queue set in caller storage. The storage holds `length` handles.
///
/// # Examples
///
/// ```
/// let mut object = oxide_rtos::StaticQueue_t { bytes: [0; 768] };
/// let mut storage = [0u8; 2 * core::mem::size_of::<usize>()];
/// assert!(!oxide_rtos::xQueueCreateSetStatic(2, storage.as_mut_ptr(), &mut object).is_null());
/// ```
#[no_mangle]
pub extern "C" fn xQueueCreateSetStatic(
    length: UBaseType_t,
    storage: *mut u8,
    object: *mut StaticQueue_t,
) -> QueueHandle_t {
    let item = core::mem::size_of::<*mut c_void>() as UBaseType_t;
    let set = xQueueCreateStatic(length, item, storage, object);
    if !set.is_null() {
        super::run::with_kernel(|_| unsafe { (*set.cast::<Queue>()).is_set = true });
    }
    set
}

/// @relation(IRS-API-004)
///
/// Return the caller storage of a queue or semaphore created in caller storage.
/// A queue created on the heap returns `pdFALSE`. Either output may be null.
///
/// # Examples
///
/// ```
/// let mut object = oxide_rtos::StaticQueue_t { bytes: [0; 768] };
/// let sem = oxide_rtos::xSemaphoreCreateBinaryStatic(&mut object);
/// let mut got = core::ptr::null_mut();
/// assert_eq!(oxide_rtos::xQueueGenericGetStaticBuffers(sem, core::ptr::null_mut(), &mut got), oxide_rtos::pdTRUE);
/// assert_eq!(got, &mut object as *mut _);
/// ```
#[no_mangle]
pub extern "C" fn xQueueGenericGetStaticBuffers(
    queue: QueueHandle_t,
    storage: *mut *mut u8,
    object: *mut *mut StaticQueue_t,
) -> BaseType_t {
    let target = queue.cast::<Queue>();
    let code = super::run::with_kernel(|kernel| {
        if target.is_null() {
            kernel.asserts_fire();
            return pdFALSE;
        }
        unsafe {
            if !(*target).static_alloc {
                return pdFALSE;
            }
            if !storage.is_null() {
                *storage = (*target).buf;
            }
            if !object.is_null() {
                *object = target.cast();
            }
        }
        pdTRUE
    });
    super::run::flush_assert();
    code
}

/// @relation(IRS-API-004)
///
/// Reset a queue to empty. The reference second argument marks a new queue and
/// does not change the result here.
///
/// # Examples
///
/// ```
/// let queue = oxide_rtos::xQueueCreate(1, 4);
/// assert_eq!(oxide_rtos::xQueueGenericReset(queue, oxide_rtos::pdFALSE), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xQueueGenericReset(queue: QueueHandle_t, _new_queue: BaseType_t) -> BaseType_t {
    xQueueReset(queue)
}

fn queue_field(queue: QueueHandle_t, read: impl Fn(&Queue) -> UBaseType_t) -> UBaseType_t {
    let target = queue.cast::<Queue>();
    super::run::with_kernel(|_| if target.is_null() { 0 } else { unsafe { read(&*target) } })
}

/// @relation(IRS-API-004)
///
/// Return the item size in bytes that the queue was created with.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::uxQueueGetQueueItemSize(oxide_rtos::xQueueCreate(2, 4)), 4);
/// ```
#[no_mangle]
pub extern "C" fn uxQueueGetQueueItemSize(queue: QueueHandle_t) -> UBaseType_t {
    queue_field(queue, |q| q.item_size as UBaseType_t)
}

/// @relation(IRS-API-004)
///
/// Return the number of items the queue was created to hold.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::uxQueueGetQueueLength(oxide_rtos::xQueueCreate(2, 4)), 2);
/// ```
#[no_mangle]
pub extern "C" fn uxQueueGetQueueLength(queue: QueueHandle_t) -> UBaseType_t {
    queue_field(queue, |q| q.length as UBaseType_t)
}

/// @relation(IRS-API-004)
///
/// The interrupt form of [`uxQueueMessagesWaiting`].
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::uxQueueMessagesWaitingFromISR(oxide_rtos::xQueueCreate(2, 4)), 0);
/// ```
#[no_mangle]
pub extern "C" fn uxQueueMessagesWaitingFromISR(queue: QueueHandle_t) -> UBaseType_t {
    uxQueueMessagesWaiting(queue)
}

/// @relation(IRS-API-004)
///
/// Return `pdTRUE` from interrupt context when the queue holds no items.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::xQueueIsQueueEmptyFromISR(oxide_rtos::xQueueCreate(2, 4)), oxide_rtos::pdTRUE);
/// ```
#[no_mangle]
pub extern "C" fn xQueueIsQueueEmptyFromISR(queue: QueueHandle_t) -> BaseType_t {
    queue_field(queue, |q| UBaseType_t::from(q.count == 0)) as BaseType_t
}

/// @relation(IRS-API-004)
///
/// Return `pdTRUE` from interrupt context when the queue holds its full length.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::xQueueIsQueueFullFromISR(oxide_rtos::xQueueCreate(2, 4)), oxide_rtos::pdFALSE);
/// ```
#[no_mangle]
pub extern "C" fn xQueueIsQueueFullFromISR(queue: QueueHandle_t) -> BaseType_t {
    queue_field(queue, |q| UBaseType_t::from(q.count == q.length)) as BaseType_t
}

/// @relation(IRS-API-004)
///
/// Copy the front item without removing it, from interrupt context. This does not block.
///
/// # Examples
///
/// ```
/// let queue = oxide_rtos::xQueueCreate(1, 4);
/// let mut out = 0u32;
/// assert_eq!(oxide_rtos::xQueuePeekFromISR(queue, &mut out as *mut _ as *mut _), oxide_rtos::pdFAIL);
/// ```
#[no_mangle]
pub extern "C" fn xQueuePeekFromISR(queue: QueueHandle_t, item: *mut c_void) -> BaseType_t {
    let code = super::run::with_kernel(|kernel| {
        let target = queue.cast::<Queue>();
        // A semaphore has no item to copy, and the reference asserts on it.
        if !kernel.in_isr || target.is_null() || unsafe { (*target).item_size == 0 } {
            kernel.asserts_fire();
            return pdFAIL;
        }
        match queue::queue_recv_step(kernel, target, item, 0, true) {
            Step::Done(code) => code,
            Step::Blocked => pdFAIL,
        }
    });
    super::run::flush_assert();
    code
}

/// @relation(IRS-API-004)
///
/// Give a semaphore from interrupt context.
///
/// # Examples
///
/// ```
/// let sem = oxide_rtos::xSemaphoreCreateBinary();
/// let mut woken = 0;
/// let _ = oxide_rtos::xQueueGiveFromISR(sem, &mut woken);
/// ```
#[no_mangle]
pub extern "C" fn xQueueGiveFromISR(queue: QueueHandle_t, woken: *mut BaseType_t) -> BaseType_t {
    xSemaphoreGiveFromISR(queue, woken)
}

/// @relation(IRS-API-004)
///
/// Take a semaphore or mutex, blocking up to `wait` ticks.
///
/// # Examples
///
/// ```
/// let sem = oxide_rtos::xSemaphoreCreateBinary();
/// assert_eq!(oxide_rtos::xQueueSemaphoreTake(sem, 0), oxide_rtos::pdFAIL);
/// ```
#[no_mangle]
pub extern "C" fn xQueueSemaphoreTake(queue: QueueHandle_t, wait: TickType_t) -> BaseType_t {
    xSemaphoreTake(queue, wait)
}

/// @relation(IRS-API-004)
///
/// Take a recursive mutex, blocking up to `wait` ticks.
///
/// # Examples
///
/// ```
/// let mutex = oxide_rtos::xSemaphoreCreateRecursiveMutex();
/// let _ = oxide_rtos::xQueueTakeMutexRecursive(mutex, 0);
/// ```
#[no_mangle]
pub extern "C" fn xQueueTakeMutexRecursive(mutex: QueueHandle_t, wait: TickType_t) -> BaseType_t {
    xSemaphoreTakeRecursive(mutex, wait)
}

/// @relation(IRS-API-004)
///
/// Give a recursive mutex once.
///
/// # Examples
///
/// ```
/// let mutex = oxide_rtos::xSemaphoreCreateRecursiveMutex();
/// let _ = oxide_rtos::xQueueGiveMutexRecursive(mutex);
/// ```
#[no_mangle]
pub extern "C" fn xQueueGiveMutexRecursive(mutex: QueueHandle_t) -> BaseType_t {
    xSemaphoreGiveRecursive(mutex)
}

/// @relation(IRS-API-004)
///
/// Return the member of a queue set that has data, from interrupt context, or
/// null when none has data. This does not block.
///
/// # Examples
///
/// ```
/// let set = oxide_rtos::xQueueCreateSet(1);
/// oxide_rtos::set_asserts(false);
/// assert!(oxide_rtos::xQueueSelectFromSetFromISR(set).is_null());
/// ```
#[no_mangle]
pub extern "C" fn xQueueSelectFromSetFromISR(set: QueueHandle_t) -> QueueHandle_t {
    let target = set.cast::<Queue>();
    if target.is_null() || !super::run::with_kernel(|_| unsafe { (*target).live && (*target).is_set }) {
        return ptr::null_mut();
    }
    let mut member: QueueHandle_t = ptr::null_mut();
    let mut woken = pdFALSE;
    if xQueueReceiveFromISR(set, (&mut member as *mut QueueHandle_t).cast(), &mut woken) == pdPASS {
        member
    } else {
        ptr::null_mut()
    }
}
