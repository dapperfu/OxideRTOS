/*
 * Semaphore services. These are queues with a zero-size item.
 *
 * @relation(SRS-SEM-001)
 */
#ifndef INC_SEMPHR_H
#define INC_SEMPHR_H

#include "queue.h"

typedef QueueHandle_t SemaphoreHandle_t;

/* @relation(LLR-SEM-001-01) */
/* @relation(SRS-SEM-002) */
SemaphoreHandle_t xSemaphoreCreateBinary(void);
/* @relation(LLR-SEM-001-02) */
SemaphoreHandle_t xSemaphoreCreateBinaryStatic(StaticQueue_t *pxStaticSemaphore);
/* @relation(LLR-SEM-001-03) */
/* @relation(SRS-SEM-004) */
SemaphoreHandle_t xSemaphoreCreateCounting(UBaseType_t uxMaxCount, UBaseType_t uxInitialCount);
/* @relation(LLR-SEM-001-04) */
/* @relation(SRS-SEM-004) */
SemaphoreHandle_t xSemaphoreCreateCountingStatic(UBaseType_t uxMaxCount, UBaseType_t uxInitialCount, StaticQueue_t *pxStaticSemaphore);
/* @relation(LLR-SEM-001-05) */
SemaphoreHandle_t xSemaphoreCreateMutex(void);
/* @relation(LLR-SEM-001-06) */
SemaphoreHandle_t xSemaphoreCreateMutexStatic(StaticQueue_t *pxMutexBuffer);
/* @relation(LLR-SEM-001-07) */
SemaphoreHandle_t xSemaphoreCreateRecursiveMutex(void);
/* @relation(LLR-SEM-001-08) */
SemaphoreHandle_t xSemaphoreCreateRecursiveMutexStatic(StaticQueue_t *pxMutexBuffer);
/* @relation(SRS-SEM-003) */
BaseType_t xSemaphoreTake(SemaphoreHandle_t xSemaphore, TickType_t xTicksToWait);
/* @relation(SRS-SEM-003) */
BaseType_t xSemaphoreGive(SemaphoreHandle_t xSemaphore);
/* @relation(SRS-SEM-006) */
BaseType_t xSemaphoreTakeRecursive(SemaphoreHandle_t xMutex, TickType_t xTicksToWait);
/* @relation(SRS-SEM-006) */
BaseType_t xSemaphoreGiveRecursive(SemaphoreHandle_t xMutex);
/* @relation(SRS-SEM-005) */
BaseType_t xSemaphoreGiveFromISR(SemaphoreHandle_t xSemaphore, BaseType_t *pxHigherPriorityTaskWoken);

#endif
