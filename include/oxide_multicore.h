/*
 * OxideRTOS multicore and AMP inter-core communication C ABI.
 *
 * @relation(SRS-MC-001)
 * @relation(SRS-AMP-002)
 *
 * These symbols are OxideRTOS extensions used by multicore configurations.
 * They are not a claim of drop-in FreeRTOS SMP source compatibility.
 */
#ifndef OXIDE_MULTICORE_H
#define OXIDE_MULTICORE_H

#include "FreeRTOS.h"

#ifdef __cplusplus
extern "C" {
#endif

typedef struct OxideIccEndpoint {
    uint32_t capacity;
    volatile uint32_t length;
    volatile uint32_t sequence;
    volatile uint32_t peer_failed;
    uint8_t *bytes;
} OxideIccEndpoint;

UBaseType_t oxideGetCoreId(void);
BaseType_t oxideSetCoreId(UBaseType_t core);
BaseType_t oxideRequestCoreReschedule(UBaseType_t core);
BaseType_t oxideTakeCoreReschedule(UBaseType_t core);
BaseType_t oxideEnterMulticoreCritical(void);
BaseType_t oxideExitMulticoreCritical(void);
#define portGET_CORE_ID() oxideGetCoreId()
#define portYIELD_CORE(x) oxideRequestCoreReschedule((UBaseType_t)(x))

BaseType_t oxideIccInit(OxideIccEndpoint *endpoint, uint8_t *bytes, uint32_t capacity);
BaseType_t oxideIccSend(OxideIccEndpoint *endpoint, const uint8_t *data, uint32_t len);
uint32_t oxideIccReceive(OxideIccEndpoint *endpoint, uint8_t *data, uint32_t max_len);
BaseType_t oxideIccMarkPeerFailed(OxideIccEndpoint *endpoint);

#ifdef __cplusplus
}
#endif

#endif
