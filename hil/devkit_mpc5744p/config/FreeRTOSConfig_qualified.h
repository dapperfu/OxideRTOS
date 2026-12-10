/*
 * Qualified-configuration FreeRTOSConfig for HIL documentation.
 * Numeric values match include/FreeRTOSConfig.h and src/config.rs.
 *
 * HIL images built with CONFIG=qualified use the crate adaptation constants.
 * This header is the checked-in record of that configuration for the bench.
 *
 * @relation(SRS-ADP-001)
 */
#ifndef FREERTOS_CONFIG_H
#define FREERTOS_CONFIG_H

#define configTICK_RATE_HZ 1000
#define configMAX_PRIORITIES 8
#define configMINIMAL_STACK_SIZE 256
#define configTOTAL_HEAP_SIZE (64 * 1024)
/* @relation(SRS-ADP-003) */
#define configUSE_PREEMPTION 1
#define configUSE_TIME_SLICING 1
/* @relation(SRS-ADP-005) */
#define configUSE_MUTEXES 1
#define configUSE_RECURSIVE_MUTEXES 1
#define configUSE_COUNTING_SEMAPHORES 1
/* @relation(SRS-ADP-004) */
#define configSUPPORT_STATIC_ALLOCATION 1
#define configSUPPORT_DYNAMIC_ALLOCATION 1
#define configUSE_TIMERS 1
#define configTIMER_TASK_PRIORITY (configMAX_PRIORITIES - 1)
#define configTIMER_QUEUE_LENGTH 10
#define configUSE_TASK_NOTIFICATIONS 1
#define configTASK_NOTIFICATION_ARRAY_ENTRIES 1
#define configUSE_16_BIT_TICKS 0
/* @relation(SRS-ADP-002) */
#define configNUMBER_OF_CORES 1
#define configUSE_IDLE_HOOK 1
#define configUSE_TICK_HOOK 1
#define configUSE_MALLOC_FAILED_HOOK 1
#define configCHECK_FOR_STACK_OVERFLOW 2
#define configUSE_QUEUE_SETS 1
#define configMAX_TASK_NAME_LEN 16

#endif
