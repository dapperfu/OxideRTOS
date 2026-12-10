/*
 * Event groups.
 *
 * @relation(SRS-EVT-001)
 */
#ifndef INC_EVENT_GROUPS_H
#define INC_EVENT_GROUPS_H

/* @relation(IRS-API-003) This header is part of the IF-API header set. */

#ifndef INC_FREERTOS_H
#error "include FreeRTOS.h must appear before event_groups.h"
#endif

/* @relation(IRS-API-004) The reference event_groups.h includes timers.h. */
#include "timers.h"

typedef TickType_t EventBits_t;
struct EventGroupDef_t;
/* @relation(LLR-API-005-08) */
typedef struct EventGroupDef_t *EventGroupHandle_t;

typedef struct {
    uint8_t bytes[256];
} StaticEventGroup_t;

EventGroupHandle_t xEventGroupCreate(void);
EventGroupHandle_t xEventGroupCreateStatic(StaticEventGroup_t *pxEventGroupBuffer);
EventBits_t xEventGroupWaitBits(EventGroupHandle_t xEventGroup, EventBits_t uxBitsToWaitFor, BaseType_t xClearOnExit, BaseType_t xWaitForAllBits, TickType_t xTicksToWait);
EventBits_t xEventGroupSetBits(EventGroupHandle_t xEventGroup, EventBits_t uxBitsToSet);
BaseType_t xEventGroupSetBitsFromISR(EventGroupHandle_t xEventGroup, EventBits_t uxBitsToSet, BaseType_t *pxHigherPriorityTaskWoken);
EventBits_t xEventGroupClearBits(EventGroupHandle_t xEventGroup, EventBits_t uxBitsToClear);
EventBits_t xEventGroupSync(EventGroupHandle_t xEventGroup, EventBits_t uxBitsToSet, EventBits_t uxBitsToWaitFor, TickType_t xTicksToWait);
void vEventGroupDelete(EventGroupHandle_t xEventGroup);

/*
 * @relation(IRS-API-004)
 * Names the FreeRTOS Kernel V11.3.3 event_groups.h publishes for this
 * configuration, with the 32-bit tick control bits.
 */
#define eventCLEAR_EVENTS_ON_EXIT_BIT ((uint32_t)0x01000000U)
#define eventUNBLOCKED_DUE_TO_BIT_SET ((uint32_t)0x02000000U)
#define eventWAIT_FOR_ALL_BITS ((uint32_t)0x04000000U)
#define eventEVENT_BITS_CONTROL_BYTES ((uint32_t)0xff000000U)

BaseType_t xEventGroupClearBitsFromISR(EventGroupHandle_t xEventGroup, const EventBits_t uxBitsToClear);
EventBits_t xEventGroupGetBitsFromISR(EventGroupHandle_t xEventGroup);
BaseType_t xEventGroupGetStaticBuffer(EventGroupHandle_t xEventGroup, StaticEventGroup_t **ppxEventGroupBuffer);
void vEventGroupSetBitsCallback(void *pvEventGroup, uint32_t ulBitsToSet);
void vEventGroupClearBitsCallback(void *pvEventGroup, uint32_t ulBitsToClear);

#define xEventGroupGetBits(xEventGroup) xEventGroupClearBits((xEventGroup), 0)

#endif
