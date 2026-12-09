# WCET and stack analysis (engineering draft)

## Method

1. Identify kernel services exercised in the safety-oriented configuration.
2. Bound loops by compile-time capacities (`configMAX_PRIORITIES`, object counts, trie nodes).
3. Measure on target where available; measurement is not a proof of WCET.
4. Record compiler, optimization, clock, wait-states, and cache state with every measurement.

## Current status

| Item | Status |
| --- | --- |
| Structural bound on ready/delay structures | Designed toward SSS-PREC / SRS-PREC-001 |
| Host timing measurements | Not WCET evidence |
| DEVKIT-MPC5744P comparative timing | BLOCKED for agent host (no serial device); owner-side possible |
| QEMU e200 timing | BLOCKED (`/projects/qemu` absent) |
| Stack high-water API | Present (`uxTaskGetStackHighWaterMark`) |
| Configuration-specific stack ceilings | Application-supplied stack sizes; analysis per image required |

## Stack

Each task stack is application-owned. Kernel context-switch frames:

| Port | Frame contents (cooperative switch) |
| --- | --- |
| x86_64 | Callee-saved GPRs + return |
| e200 VLE | 96-byte EABI frame |
| Cortex-M4F | r4-r11, lr, s16-s31 |
| RV32IMAC | s0-s11, ra |

## Schedulability

OxideRTOS does not guarantee application deadlines. Integrators must apply response-time analysis with measured/analyzed kernel interference, blocking, and release jitter for their task set.
