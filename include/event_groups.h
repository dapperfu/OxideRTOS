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

typedef TickType_t EventBits_t;
struct EventGroupDef_t;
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

#endif
