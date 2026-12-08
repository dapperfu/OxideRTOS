/*
 * Software timers. Callbacks run in the timer service task.
 *
 * @relation(SRS-TMR-001)
 */
#ifndef INC_TIMERS_H
#define INC_TIMERS_H

#ifndef INC_FREERTOS_H
#error "include FreeRTOS.h must appear before timers.h"
#endif

struct tmrTimerControl;
typedef struct tmrTimerControl *TimerHandle_t;
typedef void (*TimerCallbackFunction_t)(TimerHandle_t xTimer);
typedef void (*PendedFunction_t)(void *pvParameter1, uint32_t ulParameter2);

typedef struct {
    uint8_t bytes[256];
} StaticTimer_t;

TimerHandle_t xTimerCreate(const char *pcTimerName, TickType_t xTimerPeriodInTicks, BaseType_t xAutoReload, void *pvTimerID, TimerCallbackFunction_t pxCallbackFunction);
TimerHandle_t xTimerCreateStatic(const char *pcTimerName, TickType_t xTimerPeriodInTicks, BaseType_t xAutoReload, void *pvTimerID, TimerCallbackFunction_t pxCallbackFunction, StaticTimer_t *pxTimerBuffer);
BaseType_t xTimerGenericCommand(TimerHandle_t xTimer, BaseType_t xCommandID, TickType_t xOptionalValue, BaseType_t *pxHigherPriorityTaskWoken, TickType_t xTicksToWait);
BaseType_t xTimerStart(TimerHandle_t xTimer, TickType_t xTicksToWait);
/* @relation(LLR-TMR-003-01) */
BaseType_t xTimerStartFromISR(TimerHandle_t xTimer, BaseType_t *pxHigherPriorityTaskWoken);
BaseType_t xTimerStop(TimerHandle_t xTimer, TickType_t xTicksToWait);
/* @relation(LLR-TMR-003-02) */
BaseType_t xTimerStopFromISR(TimerHandle_t xTimer, BaseType_t *pxHigherPriorityTaskWoken);
BaseType_t xTimerReset(TimerHandle_t xTimer, TickType_t xTicksToWait);
/* @relation(LLR-TMR-003-03) */
BaseType_t xTimerResetFromISR(TimerHandle_t xTimer, BaseType_t *pxHigherPriorityTaskWoken);
BaseType_t xTimerChangePeriod(TimerHandle_t xTimer, TickType_t xNewPeriod, TickType_t xTicksToWait);
/* @relation(LLR-TMR-003-04) */
BaseType_t xTimerChangePeriodFromISR(TimerHandle_t xTimer, TickType_t xNewPeriod, BaseType_t *pxHigherPriorityTaskWoken);
BaseType_t xTimerDelete(TimerHandle_t xTimer, TickType_t xTicksToWait);
BaseType_t xTimerPendFunctionCall(PendedFunction_t xFunctionToPend, void *pvParameter1, uint32_t ulParameter2, TickType_t xTicksToWait);
/* @relation(SRS-TMR-006) */
BaseType_t xTimerPendFunctionCallFromISR(PendedFunction_t xFunctionToPend, void *pvParameter1, uint32_t ulParameter2, BaseType_t *pxHigherPriorityTaskWoken);
BaseType_t xTimerIsTimerActive(TimerHandle_t xTimer);

#endif
