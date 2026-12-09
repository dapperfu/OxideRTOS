# Cortex-M33 port assumptions

Requirement: SSS-PORT-006 / SRS-PORT-007.

| Item | Assumption |
| --- | --- |
| Rust target | `thumbv8m.main-none-eabihf` |
| Architecture | ARMv8-M Mainline with FPv5-SP |
| Context switch | Cooperative callee-saved save/restore of `r4-r11`, `lr`, and `s16-s31` |
| Interrupt masking | `oxide_port_mask_interrupts` / `oxide_port_unmask_interrupts` use `cpsid i` / `cpsie i` |
| TrustZone | Secure/Non-Secure partition tables and SAU programming are BSP hooks only |
| TrustZone claim | This port does **not** claim TrustZone certification or secure-world assurance |
| MPU hooks | PMSAv8 region programming remains a platform/MPU-module responsibility |
| Exception model | SysTick / PendSV / NVIC (or vendor IRQ) wiring is platform-owned |
| Privilege | Kernel runs privileged unless the BSP documents an alternate model |

TrustZone and SAU artifacts supplied by a board support package are integration points, not evidence of a certified separation.
