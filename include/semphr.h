/*
 * Semaphore services. These are queues with a zero-size item.
 *
 * @relation(SRS-SEM-001)
 */
#ifndef INC_SEMPHR_H
#define INC_SEMPHR_H

/* @relation(IRS-API-003) This header is part of the IF-API header set. */

#include "queue.h"

/* @relation(LLR-API-005-06) */
typedef QueueHandle_t SemaphoreHandle_t;

SemaphoreHandle_t xSemaphoreCreateBinary(void);
SemaphoreHandle_t xSemaphoreCreateBinaryStatic(StaticQueue_t *pxStaticSemaphore);
SemaphoreHandle_t xSemaphoreCreateCounting(UBaseType_t uxMaxCount, UBaseType_t uxInitialCount);
SemaphoreHandle_t xSemaphoreCreateCountingStatic(UBaseType_t uxMaxCount, UBaseType_t uxInitialCount, StaticQueue_t *pxStaticSemaphore);
SemaphoreHandle_t xSemaphoreCreateMutex(void);
SemaphoreHandle_t xSemaphoreCreateMutexStatic(StaticQueue_t *pxMutexBuffer);
SemaphoreHandle_t xSemaphoreCreateRecursiveMutex(void);
SemaphoreHandle_t xSemaphoreCreateRecursiveMutexStatic(StaticQueue_t *pxMutexBuffer);
BaseType_t xSemaphoreTake(SemaphoreHandle_t xSemaphore, TickType_t xTicksToWait);
BaseType_t xSemaphoreGive(SemaphoreHandle_t xSemaphore);
BaseType_t xSemaphoreTakeRecursive(SemaphoreHandle_t xMutex, TickType_t xTicksToWait);
BaseType_t xSemaphoreGiveRecursive(SemaphoreHandle_t xMutex);
BaseType_t xSemaphoreGiveFromISR(SemaphoreHandle_t xSemaphore, BaseType_t *pxHigherPriorityTaskWoken);

/*
 * @relation(IRS-API-004)
 * Names the FreeRTOS Kernel V11.3.3 semphr.h publishes for this configuration.
 */
typedef StaticQueue_t StaticSemaphore_t;
#define semBINARY_SEMAPHORE_QUEUE_LENGTH ((UBaseType_t)1U)
#define semSEMAPHORE_QUEUE_ITEM_LENGTH ((UBaseType_t)0U)
#define semGIVE_BLOCK_TIME ((TickType_t)0U)
#define vSemaphoreCreateBinary(xSemaphore)                                                                       \
    do {                                                                                                         \
        (xSemaphore) = xQueueGenericCreate((UBaseType_t)1, semSEMAPHORE_QUEUE_ITEM_LENGTH, queueQUEUE_TYPE_BINARY_SEMAPHORE); \
        if ((xSemaphore) != NULL) {                                                                              \
            (void)xSemaphoreGive((xSemaphore));                                                                  \
        }                                                                                                        \
    } while (0)
#define xSemaphoreTakeFromISR(xSemaphore, pxHigherPriorityTaskWoken) \
    xQueueReceiveFromISR((QueueHandle_t)(xSemaphore), NULL, (pxHigherPriorityTaskWoken))
#define vSemaphoreDelete(xSemaphore) vQueueDelete((QueueHandle_t)(xSemaphore))
#define uxSemaphoreGetCount(xSemaphore) uxQueueMessagesWaiting((QueueHandle_t)(xSemaphore))
#define uxSemaphoreGetCountFromISR(xSemaphore) uxQueueMessagesWaitingFromISR((QueueHandle_t)(xSemaphore))
#define xSemaphoreGetStaticBuffer(xSemaphore, ppxSemaphoreBuffer) \
    xQueueGenericGetStaticBuffers((QueueHandle_t)(xSemaphore), NULL, (ppxSemaphoreBuffer))

#endif
