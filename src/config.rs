//! Adaptation parameters.
//!
//! @relation(SRS-ADP-001)
//!
//! The numeric values match `include/FreeRTOSConfig.h`. The qualified configuration is the
//! set of values in that header. Host tests may override preemption and time slicing through
//! the test-hooks feature, which is not part of the qualified configuration.

/// Tick frequency in hertz.
pub const configTICK_RATE_HZ: u32 = 1000;
/// Number of priorities. Legal priorities are `0 .. configMAX_PRIORITIES`.
pub const configMAX_PRIORITIES: usize = 8;
/// Suggested minimum stack depth in words.
pub const configMINIMAL_STACK_SIZE: u32 = 256;
/// Heap size in bytes for dynamic kernel services.
pub const configTOTAL_HEAP_SIZE: usize = 64 * 1024;
/// Qualified configuration uses fixed-priority preemption.
pub const configUSE_PREEMPTION: u32 = 1;
/// Equal-priority tasks rotate on the tick when preemption is on.
pub const configUSE_TIME_SLICING: u32 = 1;
/// Mutex services are present.
pub const configUSE_MUTEXES: u32 = 1;
/// Recursive mutex services are present.
pub const configUSE_RECURSIVE_MUTEXES: u32 = 1;
/// Counting semaphores are present.
pub const configUSE_COUNTING_SEMAPHORES: u32 = 1;
/// Static allocation services are present.
pub const configSUPPORT_STATIC_ALLOCATION: u32 = 1;
/// Dynamic allocation services are present.
pub const configSUPPORT_DYNAMIC_ALLOCATION: u32 = 1;
/// Software timers are present.
pub const configUSE_TIMERS: u32 = 1;
/// Priority of the timer service task.
pub const configTIMER_TASK_PRIORITY: usize = configMAX_PRIORITIES - 1;
/// Depth of the timer command queue.
pub const configTIMER_QUEUE_LENGTH: usize = 10;
/// Task notifications are present.
pub const configUSE_TASK_NOTIFICATIONS: u32 = 1;
/// Entries in each task notification array.
pub const configTASK_NOTIFICATION_ARRAY_ENTRIES: usize = 1;
/// Tick width. Zero selects a 32-bit tick.
pub const configUSE_16_BIT_TICKS: u32 = 0;
/// Default configuration is one core. Multicore host tests enable `multicore-host`.
///
/// @relation(SRS-MC-001)
/// @relation(SRS-ADP-002)
#[cfg(not(feature = "multicore-host"))]
pub const configNUMBER_OF_CORES: u32 = 1;
/// Host SMP model uses two logical cores.
///
/// @relation(SRS-MC-001)
/// @relation(SRS-ADP-002)
#[cfg(feature = "multicore-host")]
pub const configNUMBER_OF_CORES: u32 = 2;
/// Enable FreeRTOS-named core affinity services when more than one core is configured.
///
/// @relation(SRS-MC-003)
/// @relation(SRS-MC-007)
pub const configUSE_CORE_AFFINITY: u32 = if configNUMBER_OF_CORES > 1 { 1 } else { 0 };
/// Default affinity mask for new tasks when affinity is enabled (`tskNO_AFFINITY` style).
///
/// @relation(SRS-MC-003)
pub const configTASK_DEFAULT_CORE_AFFINITY: u32 = 0xFFFF_FFFF;
/// Allow different priorities to run concurrently across cores.
///
/// @relation(SRS-MC-002)
pub const configRUN_MULTIPLE_PRIORITIES: u32 = if configNUMBER_OF_CORES > 1 { 1 } else { 0 };
/// Task preemption-disable APIs (SMP).
///
/// @relation(SRS-MC-007)
pub const configUSE_TASK_PREEMPTION_DISABLE: u32 = 0;
/// Passive idle hook enable (SMP).
///
/// @relation(SRS-MC-007)
pub const configUSE_PASSIVE_IDLE_HOOK: u32 = 0;
/// Idle hook is enabled.
pub const configUSE_IDLE_HOOK: u32 = 1;
/// Tick hook is enabled.
pub const configUSE_TICK_HOOK: u32 = 1;
/// Malloc-failed hook is enabled.
pub const configUSE_MALLOC_FAILED_HOOK: u32 = 1;
/// Stack overflow check method. `2` checks the painted stack base.
pub const configCHECK_FOR_STACK_OVERFLOW: u32 = 2;
/// Queue sets are present.
pub const configUSE_QUEUE_SETS: u32 = 1;
/// Task name capacity, including the terminating null.
pub const configMAX_TASK_NAME_LEN: usize = 16;
/// Include priority set.
pub const INCLUDE_vTaskPrioritySet: u32 = 1;
/// Include priority get.
pub const INCLUDE_uxTaskPriorityGet: u32 = 1;
/// Include task delete.
pub const INCLUDE_vTaskDelete: u32 = 1;
/// Include suspend. Also gives `portMAX_DELAY` its wait-forever meaning.
pub const INCLUDE_vTaskSuspend: u32 = 1;
/// Include absolute delay.
pub const INCLUDE_xTaskDelayUntil: u32 = 1;
/// Include relative delay.
pub const INCLUDE_vTaskDelay: u32 = 1;
/// Include scheduler-state query.
pub const INCLUDE_xTaskGetSchedulerState: u32 = 1;
/// Include current-task query.
pub const INCLUDE_xTaskGetCurrentTaskHandle: u32 = 1;
/// Include stack high-water query.
pub const INCLUDE_uxTaskGetStackHighWaterMark: u32 = 1;
/// Include idle-task handle query.
pub const INCLUDE_xTaskGetIdleTaskHandle: u32 = 1;
/// Include task-state query.
pub const INCLUDE_eTaskGetState: u32 = 1;
/// Include pended function calls.
pub const INCLUDE_xTimerPendFunctionCall: u32 = 1;
/// Include abort delay.
pub const INCLUDE_xTaskAbortDelay: u32 = 1;
/// Include task lookup by name.
pub const INCLUDE_xTaskGetHandle: u32 = 1;
/// Include resume from an interrupt.
pub const INCLUDE_xTaskResumeFromISR: u32 = 1;

/// Application event-bit mask.
///
/// Sixteen-bit ticks leave 8 application bits. Wider ticks leave 24.
#[must_use]
pub const fn event_application_bits(use_16_bit_ticks: bool) -> u32 {
    if use_16_bit_ticks {
        0x00FF
    } else {
        0x00FF_FFFF
    }
}

/// @relation(SRS-ENV-002)
#[must_use]
pub const fn tick_period_hz() -> u32 {
    configTICK_RATE_HZ
}
