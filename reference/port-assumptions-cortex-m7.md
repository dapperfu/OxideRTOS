# Cortex-M7 port assumptions

Requirement: SSS-PORT-006 / SRS-PORT-006.

This profile uses the same Rust target triple as Cortex-M4F (`thumbv7em-none-eabihf`)
but is selected with the `cortex-m7` Cargo feature. Cache, TCM, and barrier rules are
not inherited from the M4F port.

| Item | Assumption |
| --- | --- |
| Rust target | `thumbv7em-none-eabihf` with `--features cortex-m7` |
| Architecture | ARMv7E-M with FPv5-SP (or board FPU as documented by the BSP) |
| Context switch | Cooperative callee-saved save/restore of `r4-r11`, `lr`, and `s16-s31` |
| Instruction/data cache | BSP owns enable, invalidate, and clean; the kernel switch does not flush caches |
| TCM | ITCM/DTCM layout and linker placement are BSP-owned; the port does not map TCM |
| Barriers | Use `oxide_port_m7_dmb`, `oxide_port_m7_dsb`, and `oxide_port_m7_isb` after cache or MPU updates |
| Exception model | SysTick / PendSV / NVIC wiring is platform-owned |
| Privilege | Kernel runs privileged; unprivileged task mode is optional MPU work |
| MPU | Same PMSAv7 integration points as M4F; region programming is SRS-PROT-002 |

Do not treat an M4F board image as an M7 image. Cache and TCM make the memory model different.
