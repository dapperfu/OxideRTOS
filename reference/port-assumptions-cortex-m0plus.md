# Cortex-M0+ port assumptions

Requirement: SSS-PORT-006 / SRS-PORT-008.

| Item | Assumption |
| --- | --- |
| Rust target | `thumbv6m-none-eabi` |
| Architecture | ARMv6-M, Thumb-1 only |
| Floating point | None; the port never saves or restores FP registers |
| Context switch | Cooperative save/restore of `r4`-`r11` and `lr` using Thumb-1 sequences |
| Exception model | SysTick / PendSV / NVIC wiring is platform-owned |
| Atomics | ARMv6-M has no exclusive-monitor CAS; the crate uses `portable-atomic` with `unsafe-assume-single-core` on this target |
| Privilege | Kernel runs privileged |

Do not reuse Cortex-M4F hard-float stack frames on M0+.
