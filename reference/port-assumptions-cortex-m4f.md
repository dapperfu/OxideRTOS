# Cortex-M4F port assumptions

Requirement: SSS-PORT-003 / SRS-PORT-003.

| Item | Assumption |
| --- | --- |
| Rust target | `thumbv7em-none-eabihf` |
| Architecture | ARMv7E-M with FPv4-SP |
| Context switch | Cooperative callee-saved save/restore of `r4-r11`, `lr`, and `s16-s31` |
| Exception model | SysTick / PendSV / NVIC wiring is platform-owned |
| Privilege | Kernel runs privileged; unprivileged task mode is optional MPU work |
| MPU | Integration points only; no claim of isolation without hardware programming |
| Atomics | Use ARM exclusive-monitor atomics provided by the target |

Floating-point lazy stacking under exceptions remains a platform interrupt-integration concern.
