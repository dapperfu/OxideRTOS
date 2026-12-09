/*
 * Host-oriented C++ ABI smoke for OxideRTOS public headers.
 *
 * @relation(SRS-IF-001)
 * @relation(IRS-API-007)
 */
#include "FreeRTOS.h"
#include "task.h"
#include "oxide_multicore.h"

extern "C" void cxx_smoke_task(void *arg)
{
    (void)arg;
    vTaskDelay(1);
    vTaskEndScheduler();
}

int main()
{
    TaskHandle_t handle = nullptr;
    (void)xTaskCreate(cxx_smoke_task, "cxx", 256, nullptr, 1, &handle);
    (void)oxideGetCoreId();
    return 0;
}
