/*
 * Base types for the C application interface.
 *
 * @relation(IRS-API-005)
 */
#ifndef INC_FREERTOS_H
#define INC_FREERTOS_H

/* @relation(IRS-API-003) This header is part of the IF-API header set. */

#include <stddef.h>
#include <stdint.h>
#include "FreeRTOSConfig.h"

/* @relation(LLR-API-005-01) */
typedef int32_t BaseType_t;
/* @relation(LLR-API-005-02) */
typedef uint32_t UBaseType_t;
/* @relation(LLR-API-005-03) */
typedef uint32_t TickType_t;
typedef uint32_t StackType_t;

/* @relation(LLR-API-005-12) */
#define pdTRUE ((BaseType_t)1)
/* @relation(LLR-API-005-13) */
#define pdFALSE ((BaseType_t)0)
/* @relation(LLR-API-005-14) */
#define pdPASS pdTRUE
/* @relation(LLR-API-005-15) */
#define pdFAIL pdFALSE
/* @relation(LLR-API-005-16) */
#define portMAX_DELAY ((TickType_t)0xffffffffUL)

#define errQUEUE_FULL ((BaseType_t)0)
#define errQUEUE_EMPTY ((BaseType_t)0)
#define errCOULD_NOT_ALLOCATE_REQUIRED_MEMORY ((BaseType_t)-1)

/* @relation(SRS-STATE-006) */
#define taskSCHEDULER_SUSPENDED ((BaseType_t)0)
#define taskSCHEDULER_NOT_STARTED ((BaseType_t)1)
#define taskSCHEDULER_RUNNING ((BaseType_t)2)

#define queueSEND_TO_BACK ((BaseType_t)0)
#define queueSEND_TO_FRONT ((BaseType_t)1)
#define queueOVERWRITE ((BaseType_t)2)

#define tmrCOMMAND_EXECUTE_CALLBACK ((BaseType_t)-1)
#define tmrCOMMAND_START ((BaseType_t)1)
#define tmrCOMMAND_RESET ((BaseType_t)2)
#define tmrCOMMAND_STOP ((BaseType_t)3)
#define tmrCOMMAND_CHANGE_PERIOD ((BaseType_t)4)
#define tmrCOMMAND_DELETE ((BaseType_t)5)
#define tmrCOMMAND_START_FROM_ISR ((BaseType_t)6)
#define tmrCOMMAND_RESET_FROM_ISR ((BaseType_t)7)
#define tmrCOMMAND_STOP_FROM_ISR ((BaseType_t)8)
#define tmrCOMMAND_CHANGE_PERIOD_FROM_ISR ((BaseType_t)9)

/* @relation(IRS-API-004) Defaults the reference supplies when FreeRTOSConfig.h leaves them out. */
#ifndef configSTATS_BUFFER_MAX_LENGTH
#define configSTATS_BUFFER_MAX_LENGTH 0xFFFF
#endif
#ifndef configSTACK_DEPTH_TYPE
#define configSTACK_DEPTH_TYPE StackType_t
#endif
#ifndef configRUN_TIME_COUNTER_TYPE
#define configRUN_TIME_COUNTER_TYPE uint32_t
#endif
#ifndef portNUM_CONFIGURABLE_REGIONS
#define portNUM_CONFIGURABLE_REGIONS 1
#endif

#endif
