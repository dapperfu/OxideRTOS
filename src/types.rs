//! Public types and constants of IF-API.
//!
//! @relation(IRS-API-005)

use core::ffi::c_void;

/// @relation(LLR-API-005-01)
///
/// Signed integer the port uses for truth values and status codes.
///
/// # Examples
///
/// ```
/// use oxide_rtos::BaseType_t;
/// let status: BaseType_t = 1;
/// assert_eq!(status, 1);
/// ```
pub type BaseType_t = i32;

/// @relation(LLR-API-005-02)
///
/// Unsigned integer the port uses for counts and priorities.
///
/// # Examples
///
/// ```
/// use oxide_rtos::UBaseType_t;
/// let priority: UBaseType_t = 1;
/// assert_eq!(priority, 1);
/// ```
pub type UBaseType_t = u32;

/// @relation(LLR-API-005-03)
///
/// Tick count. The qualified configuration uses a 32-bit tick.
///
/// # Examples
///
/// ```
/// use oxide_rtos::{xTaskGetTickCount, TickType_t};
/// let tick: TickType_t = xTaskGetTickCount();
/// assert_eq!(tick, 0);
/// ```
pub type TickType_t = u32;

/// @relation(LLR-API-005-04)
///
/// Opaque task handle. A null handle means the calling task where the reference says so.
///
/// # Examples
///
/// ```
/// use oxide_rtos::TaskHandle_t;
/// use core::ptr;
/// let handle: TaskHandle_t = ptr::null_mut();
/// assert!(handle.is_null());
/// ```
pub type TaskHandle_t = *mut c_void;

/// @relation(LLR-API-005-05)
///
/// Opaque queue handle.
///
/// # Examples
///
/// ```
/// use oxide_rtos::QueueHandle_t;
/// use core::ptr;
/// let handle: QueueHandle_t = ptr::null_mut();
/// assert!(handle.is_null());
/// ```
pub type QueueHandle_t = *mut c_void;

/// @relation(LLR-API-005-06)
///
/// Opaque semaphore handle. Semaphores are queue objects.
///
/// # Examples
///
/// ```
/// use oxide_rtos::SemaphoreHandle_t;
/// use core::ptr;
/// let handle: SemaphoreHandle_t = ptr::null_mut();
/// assert!(handle.is_null());
/// ```
pub type SemaphoreHandle_t = *mut c_void;

/// @relation(LLR-API-005-07)
///
/// Opaque timer handle.
///
/// # Examples
///
/// ```
/// use oxide_rtos::TimerHandle_t;
/// use core::ptr;
/// let handle: TimerHandle_t = ptr::null_mut();
/// assert!(handle.is_null());
/// ```
pub type TimerHandle_t = *mut c_void;

/// @relation(LLR-API-005-08)
///
/// Opaque event-group handle.
///
/// # Examples
///
/// ```
/// use oxide_rtos::EventGroupHandle_t;
/// use core::ptr;
/// let handle: EventGroupHandle_t = ptr::null_mut();
/// assert!(handle.is_null());
/// ```
pub type EventGroupHandle_t = *mut c_void;

/// @relation(LLR-API-005-09)
///
/// Opaque stream-buffer handle.
///
/// # Examples
///
/// ```
/// use oxide_rtos::StreamBufferHandle_t;
/// use core::ptr;
/// let handle: StreamBufferHandle_t = ptr::null_mut();
/// assert!(handle.is_null());
/// ```
pub type StreamBufferHandle_t = *mut c_void;

/// @relation(LLR-API-005-10)
///
/// Opaque message-buffer handle.
///
/// # Examples
///
/// ```
/// use oxide_rtos::MessageBufferHandle_t;
/// use core::ptr;
/// let handle: MessageBufferHandle_t = ptr::null_mut();
/// assert!(handle.is_null());
/// ```
pub type MessageBufferHandle_t = *mut c_void;

/// @relation(LLR-API-005-11)
///
/// Task entry function.
///
/// # Examples
///
/// ```
/// use oxide_rtos::TaskFunction_t;
/// extern "C" fn task(_arg: *mut core::ffi::c_void) {}
/// let entry: TaskFunction_t = Some(task);
/// assert!(entry.is_some());
/// ```
pub type TaskFunction_t = Option<extern "C" fn(*mut c_void)>;

/// Timer callback. The timer handle is the argument.
pub type TimerCallbackFunction_t = Option<extern "C" fn(TimerHandle_t)>;

/// Pended function invoked by the timer service task.
pub type PendedFunction_t = Option<extern "C" fn(*mut c_void, u32)>;

/// @relation(IRS-API-004)
///
/// Stream buffer completion callback, with the reference signature. This
/// configuration does not call it.
pub type StreamBufferCallbackFunction_t = Option<extern "C" fn(StreamBufferHandle_t, BaseType_t, *mut BaseType_t)>;

/// Stack word.
pub type StackType_t = u32;

/// @relation(LLR-API-005-12)
///
/// True value used by the kernel interface.
///
/// # Examples
///
/// ```
/// use oxide_rtos::{pdTRUE, BaseType_t};
/// let value: BaseType_t = pdTRUE;
/// assert_eq!(value, 1);
/// ```
pub const pdTRUE: BaseType_t = 1;

/// @relation(LLR-API-005-13)
///
/// False value used by the kernel interface.
///
/// # Examples
///
/// ```
/// use oxide_rtos::{pdFALSE, BaseType_t};
/// let value: BaseType_t = pdFALSE;
/// assert_eq!(value, 0);
/// ```
pub const pdFALSE: BaseType_t = 0;

/// @relation(LLR-API-005-14)
///
/// Success value used by the kernel interface.
///
/// # Examples
///
/// ```
/// use oxide_rtos::pdPASS;
/// assert_eq!(pdPASS, 1);
/// ```
pub const pdPASS: BaseType_t = pdTRUE;

/// @relation(LLR-API-005-15)
///
/// Failure value used by the kernel interface.
///
/// # Examples
///
/// ```
/// use oxide_rtos::pdFAIL;
/// assert_eq!(pdFAIL, 0);
/// ```
pub const pdFAIL: BaseType_t = pdFALSE;

/// @relation(LLR-API-005-16)
///
/// Wait-forever delay when `INCLUDE_vTaskSuspend` is 1.
///
/// # Examples
///
/// ```
/// use oxide_rtos::portMAX_DELAY;
/// assert_eq!(portMAX_DELAY, u32::MAX);
/// ```
pub const portMAX_DELAY: TickType_t = TickType_t::MAX;

/// Queue send or receive could not finish because the queue was full.
pub const errQUEUE_FULL: BaseType_t = 0;
/// Queue send or receive could not finish because the queue was empty.
pub const errQUEUE_EMPTY: BaseType_t = 0;
/// Dynamic allocation could not obtain the requested memory.
pub const errCOULD_NOT_ALLOCATE_REQUIRED_MEMORY: BaseType_t = -1;

/// Scheduler is suspended.
///
/// @relation(SRS-STATE-006)
pub const taskSCHEDULER_SUSPENDED: BaseType_t = 0;
/// Scheduler has not been started.
///
/// @relation(SRS-STATE-006)
pub const taskSCHEDULER_NOT_STARTED: BaseType_t = 1;
/// Scheduler is running.
///
/// @relation(SRS-STATE-006)
pub const taskSCHEDULER_RUNNING: BaseType_t = 2;

/// Append a queue item.
pub const queueSEND_TO_BACK: BaseType_t = 0;
/// Place a queue item so it is received next.
pub const queueSEND_TO_FRONT: BaseType_t = 1;
/// Replace the single item of a length-one queue.
pub const queueOVERWRITE: BaseType_t = 2;

/// @relation(SRS-TASK-010)
///
/// Task state values named by the reference.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum eTaskState {
    /// The task is the current task.
    eRunning = 0,
    /// The task can run and is not current.
    eReady = 1,
    /// The task is waiting for time or an object.
    eBlocked = 2,
    /// The task was suspended, or the reference reports an indefinite block as suspended
    /// only when it is not also waiting on an object or notification.
    eSuspended = 3,
    /// The task was deleted and has not been reaped.
    eDeleted = 4,
    /// The handle does not name a task.
    eInvalid = 5,
}

/// @relation(SRS-NTF-002)
///
/// Notification update actions.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum eNotifyAction {
    /// Mark a notification pending and leave the value unchanged.
    eNoAction = 0,
    /// Bitwise OR the value into the notification.
    eSetBits = 1,
    /// Add one to the notification value.
    eIncrement = 2,
    /// Store the value even when a notification is already pending.
    eSetValueWithOverwrite = 3,
    /// Store the value only when a notification is not pending.
    eSetValueWithoutOverwrite = 4,
}

/// Opaque bytes the caller supplies as a task control block.
///
/// The handle returned by static task creation is the address of this object.
#[repr(C, align(16))]
pub struct StaticTask_t {
    /// Storage reserved for the kernel task record.
    pub bytes: [u8; 768],
}

/// @relation(IRS-API-004)
///
/// The tick state captured by `vTaskSetTimeOutState`, with the layout of the
/// reference `TimeOut_t`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimeOut_t {
    /// Times the tick count had wrapped when the state was captured.
    pub xOverflowCount: BaseType_t,
    /// The tick count when the state was captured.
    pub xTimeOnEntering: TickType_t,
}

/// Opaque bytes the caller supplies as a queue or semaphore control block.
#[repr(C, align(16))]
pub struct StaticQueue_t {
    /// Storage reserved for the kernel queue record.
    pub bytes: [u8; 768],
}

/// Opaque bytes the caller supplies as an event-group control block.
#[repr(C, align(16))]
pub struct StaticEventGroup_t {
    /// Storage reserved for the kernel event-group record.
    pub bytes: [u8; 256],
}

/// Opaque bytes the caller supplies as a timer control block.
#[repr(C, align(16))]
pub struct StaticTimer_t {
    /// Storage reserved for the kernel timer record.
    pub bytes: [u8; 256],
}

/// Opaque bytes the caller supplies as a stream or message buffer control block.
#[repr(C, align(16))]
pub struct StaticStreamBuffer_t {
    /// Storage reserved for the kernel buffer record.
    pub bytes: [u8; 256],
}

/// Event bits held by an event group.
pub type EventBits_t = TickType_t;
