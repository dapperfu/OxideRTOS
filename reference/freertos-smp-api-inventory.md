# FreeRTOS V11.3.3 SMP public API inventory

Baseline: FreeRTOS-Kernel tag `V11.3.3`, commit `89592801dd8b73329a7583719b7e3567b50910e5`.
Source: public headers under that tree (`include/FreeRTOS.h`, `include/task.h`). Extracted 2026-12-08.
OxideRTOS shall implement every Applicable row; Excluded rows carry rationale and must not be silently omitted from the matrix.

## Configuration macros (SMP)

| Symbol | Kind | Applicability | Notes |
| --- | --- | --- | --- |
| `configNUMBER_OF_CORES` | macro | Applicable | Already present; values ≥ 1 |
| `configUSE_CORE_AFFINITY` | macro | Applicable | Required for affinity APIs |
| `configTASK_DEFAULT_CORE_AFFINITY` | macro | Applicable | Default when affinity enabled |
| `configIDLE_AFFINITY` | macro | Applicable | Idle-task affinity policy |
| `configRUN_MULTIPLE_PRIORITIES` | macro | Applicable | Multi-priority concurrent run |
| `configUSE_TASK_PREEMPTION_DISABLE` | macro | Applicable | Preemption disable APIs |
| `configUSE_PASSIVE_IDLE_HOOK` | macro | Applicable | Passive idle hook enable |
| `configUSE_PORT_OPTIMISED_TASK_SELECTION` | macro | Excluded | FreeRTOS forbids this when `configNUMBER_OF_CORES > 1` |

## Port macros required when `configNUMBER_OF_CORES > 1`

| Symbol | Kind | Applicability | Notes |
| --- | --- | --- | --- |
| `portGET_CORE_ID` | macro/fn | Applicable | Logical core identity |
| `portYIELD_CORE` | macro/fn | Applicable | Remote yield / IPI |
| `portSET_INTERRUPT_MASK` | macro/fn | Applicable | SMP interrupt mask |
| `portCLEAR_INTERRUPT_MASK` | macro/fn | Applicable | SMP interrupt unmask |
| `portGET_TASK_LOCK` | macro/fn | Applicable | Scheduler task lock |
| `portRELEASE_TASK_LOCK` | macro/fn | Applicable | Scheduler task unlock |
| `portGET_ISR_LOCK` | macro/fn | Applicable | ISR lock |
| `portRELEASE_ISR_LOCK` | macro/fn | Applicable | ISR unlock |
| `portENTER_CRITICAL_FROM_ISR` | macro/fn | Applicable | ISR critical enter |
| `portEXIT_CRITICAL_FROM_ISR` | macro/fn | Applicable | ISR critical exit |

## Public task / affinity APIs

| Symbol | Kind | Applicability | Notes |
| --- | --- | --- | --- |
| `taskVALID_CORE_ID` | macro | Applicable | Core-id range check |
| `taskYIELD_WITHIN_API` | macro | Applicable | Maps to `vTaskYieldWithinAPI` on SMP |
| `xTaskCreateAffinitySet` | function | Applicable | Dynamic create with affinity |
| `xTaskCreateStaticAffinitySet` | function | Applicable | Static create with affinity |
| `xTaskCreateRestrictedAffinitySet` | function | Applicable when MPU | Requires MPU wrappers |
| `xTaskCreateRestrictedStaticAffinitySet` | function | Applicable when MPU | Requires MPU wrappers |
| `vTaskCoreAffinitySet` | function | Applicable | Set affinity mask |
| `vTaskCoreAffinityGet` | function | Applicable | Get affinity mask |
| `vTaskPreemptionDisable` | function | Applicable | Per-task preemption disable |
| `vTaskPreemptionEnable` | function | Applicable | Per-task preemption enable |
| `vApplicationGetPassiveIdleTaskMemory` | hook | Applicable | Passive idle static memory |
| `vApplicationPassiveIdleHook` | hook | Applicable when hook enabled | Passive idle hook |
| `xTaskGetIdleTaskHandleForCore` | function | Applicable | Per-core idle handle |
| `xTaskGetCurrentTaskHandleForCore` | function | Applicable | Per-core current handle |
| `vTaskSwitchContext` (core-id form) | function | Applicable | SMP context switch entry |
| `vTaskYieldWithinAPI` | function | Applicable | SMP yield-within-API |
| `vTaskEnterCritical` | function | Applicable | SMP critical enter |
| `vTaskExitCritical` | function | Applicable | SMP critical exit |
| `vTaskEnterCriticalFromISR` | function | Applicable | SMP ISR critical enter |
| `vTaskExitCriticalFromISR` | function | Applicable | SMP ISR critical exit |

## Naming note

FreeRTOS V11.3.3 does not publish a separate public `xTaskGetCoreID` symbol in `task.h`; core identity is obtained through `portGET_CORE_ID` (and OxideRTOS `oxideGetCoreId` for host model). OxideRTOS shall expose `portGET_CORE_ID` / `oxideGetCoreId` and shall not invent a non-baseline `xTaskGetCoreID` unless a later baseline adds it.

## Exclusions summary

| Symbol / feature | Rationale |
| --- | --- |
| `configUSE_PORT_OPTIMISED_TASK_SELECTION` with SMP | Hard error in FreeRTOS baseline when cores > 1 |
| Invented `xTaskGetCoreID` | Not in V11.3.3 public headers |

## Implementation tracking

Status columns are maintained in `reference/freertos-api-parity-matrix.md` as symbols land. This inventory is the frozen Applicable set for Phase 3.
