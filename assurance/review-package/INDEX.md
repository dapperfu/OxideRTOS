# Independent review package index

Engineering evidence package for OxideRTOS remaining SMP/multicore assurance work.
This package is **not** independent verification and **not** a certification claim.

## Checklist

| Item | Location | Status |
| --- | --- | --- |
| Requirements baseline | `reqs/` | Present |
| SMP global+affinity requirements | `reqs/srs/cap_multicore.sdoc` | Present |
| FreeRTOS SMP API inventory | `reference/freertos-smp-api-inventory.md` | Present |
| Design / unsafe inventory | `safety/`, kernel `unsafe` blocks | Present (draft) |
| Host verification | `tests/`, `verification/host-results-*.md` | Present |
| MC/DC condition coverage | `verification/mcdc/` | Present (host); target gaps labeled |
| WCET analytical + measurement procs | `verification/wcet/` | Present; physical BLOCKED |
| Owner import path | `verification/owner/` | Present; imports BLOCKED |
| MPC5748G software bring-up | `targets/`, `verification/owner/mpc5748g/` | Present; physical BLOCKED |
| Ports ARM/RISC-V + MPU | `src/port.rs`, `src/mpu/`, `reference/port-assumptions-*` | Present |
| FMEA/FTA/FFI drafts | `safety/` | Present (engineering drafts) |
| Tool gaps | `reference/toolchain-pins.md`, `reference/qemu-inspect.md` | Present |
| Applicability matrix | `reference/assurance-applicability-matrix.md` | Updated |
| Independent sign-off | `assurance/review-package/independent-signoff.md` | BLOCKED |
| Config identity | git SHA of this branch tip | Record at review time |

## Anomalies / open

- Normative DO-178C / ISO 26262 PDFs absent → clause-accurate assessment BLOCKED
- Independent reviewer not designated → sign-off BLOCKED
- Physical DEVKIT / MPC5748G evidence awaiting owner import
- `/projects/qemu` absent
