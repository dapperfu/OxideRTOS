# QEMU inspection record

Inspected 2026-12-08 for OxideRTOS remaining SMP / multicore assurance plan.
Rule: never modify `/projects/qemu` or any QEMU sources from this effort.

## `/projects/qemu`

Absent. Path `/projects/qemu` does not exist on this host.

## Host QEMU packages

| Item | Status |
| --- | --- |
| `qemu-system-x86` / `qemu-system-x86_64` | Present (`1:8.2.2+ds-0ubuntu1.18`) |
| `qemu-system-ppc` | Absent (not installed) |
| `qemu-system-arm` | Absent (not installed) |
| `qemu-system-riscv*` | Absent (not installed) |
| MPC57xx / e200 machine models | Absent / not available in installed packages |

## Classification

| Area | Working | Incomplete | Absent |
| --- | --- | --- | --- |
| Host x86_64 system emulation | Yes (generic) | Not OxideRTOS-integrated | — |
| PowerPC / MPC574x models | — | — | Yes |
| Project-local `/projects/qemu` tree | — | — | Yes |

## Disposition

QEMU remains optional. OxideRTOS verification continues with host multicore model tests and owner-side physical HIL. No QEMU source changes were made.
