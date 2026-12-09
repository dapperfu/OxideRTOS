/*
 * Host-oriented C ABI smoke for OxideRTOS public headers.
 *
 * @relation(SRS-IF-001)
 * @relation(IRS-API-007)
 *
 * Compile against include/ to verify C linkage declarations. Linking the Rust
 * static archive on the host is a separate integration step.
 */
#include "FreeRTOS.h"
#include "task.h"
#include "queue.h"
#include "semphr.h"
#include "event_groups.h"
#include "timers.h"
#include "stream_buffer.h"
#include "message_buffer.h"
#include "oxide_multicore.h"

#if defined(__cplusplus)
#error "This translation unit is the C smoke test. Build the C++ smoke separately."
#endif

static void smoke_task(void *arg)
{
    (void)arg;
    vTaskDelay(1);
    vTaskEndScheduler();
}

int main(void)
{
    TaskHandle_t handle = 0;
    QueueHandle_t queue;
    SemaphoreHandle_t sem;
    OxideIccEndpoint endpoint;
    uint8_t bytes[16];

    (void)xTaskCreate(smoke_task, "smoke", 256, 0, 1, &handle);
    queue = xQueueCreate(1, sizeof(uint32_t));
    sem = xSemaphoreCreateBinary();
    (void)queue;
    (void)sem;
    (void)oxideIccInit(&endpoint, bytes, sizeof(bytes));
    (void)oxideGetCoreId();
    return 0;
}
