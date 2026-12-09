# OxideRTOS Remaining Workstreams Plan

## Locked decisions

- **SMP model:** global priority-indexed ready queue with affinity filtering (not partitioned queues).
- **SMP API:** complete pinned FreeRTOS-Kernel V11.3.3 SMP public surface (`89592801dd8b73329a7583719b7e3567b50910e5`); explicit exclusions only.
- **MPC5748G:** full milestone (per-core images, z4 SMP, z2 AMP, concurrent SMP+AMP, 3-instance AMP, release sequencing); physical evidence owner-side / BLOCKED until hardware.
- **Ports order:** ARM M4F → M7 → M33 → M0+; RISC-V RV32IMAC → RV64GC → RV32IMAFC → RV32IMAFDC.
- **MPU:** portable interface + concrete Cortex-M MPU; e200/MPC57xx backends when docs permit; stubs never fake success.
- **MC/DC:** real LLVM/Rust MC/DC instrumentation evidence, not branch≈MC/DC.
- **WCET:** capacity/architecture analysis + DEVKIT measurement procedures/results; measurements ≠ absolute proof.
- **Normative PDFs / independent sign-off:** remain BLOCKED; produce applicability matrix updates and full review package.
- **QEMU:** optional; never modify `/projects/qemu` source from this effort.

## Current baseline to extend

- Helpers only in `src/kernel/multicore.rs`; ready lists still single-core in `src/kernel/mod.rs`.
- Ports: x86_64, e200/MPC5744P, M4F, RV32IMAC in `src/port.rs`.
- Requirements: SSS/SRS multicore exist but `SRS-MC-002` still allows “global or partitioned”; revise to **global + affinity** before SMP code.
- Evidence drafts under `safety/`; gaps listed in `plans/final-engineering-report.md`.

## Phase 0 — Persist plan and freeze inventories

1. Save this plan; commit `Requirement: None`.
2. Generate FreeRTOS SMP API inventory from pinned baseline.
3. Inspect `/projects/qemu` once; never modify QEMU sources.
4. Confirm MC/DC toolchain availability; document gaps.

## Phase 1 — Requirements-first

1. Revise `SRS-MC-002` to mandate global ready-state with affinity filtering; add LLRs/STD.
2. Add IRS/SRS for every inventoried FreeRTOS SMP symbol (or explicit exclusion).
3. Add/extend MPC5748G LLRs for full bring-up.
4. Add port requirements for M7, M33, M0+, RV64GC, RV32IMAFC, RV32IMAFDC.
5. Add portable protection + Cortex-M MPU + e200 protection requirements.
6. Add MC/DC and WCET verification requirements / STD.
7. Add owner-result import requirements under `verification/`.

## Phase 2 — Global SMP ready-queue integration

Per-core current/idle/yield-pending; affinity on Task; affinity-filtered selection; dual-run prevention; multicore critical sections; host multicore tests; single-core path unchanged when `configNUMBER_OF_CORES == 1`.

## Phase 3 — Complete FreeRTOS SMP API surface

All applicable public SMP APIs from inventory with FreeRTOS names, headers, and tests.

## Phase 4 — MPC5748G full software bring-up

Per-core images, z4 SMP, z2 AMP, concurrent and three-instance AMP, owner flash/HIL procedures; physical BLOCKED until owner evidence.

## Phase 5 — ARM / RISC-V profiles and MPU

M7 → M33 → M0+; RV64GC → RV32IMAFC → RV32IMAFDC; portable MPU + Cortex-M4F backend; e200 backends or explicit BLOCKED.

## Phase 6 — MC/DC and WCET packages

Real MC/DC instrumentation; analytical WCET + measurement procedures/import.

## Phase 7 — Review package and blocked assurance tracks

Independent review package; applicability matrix; sign-off BLOCKED; four completion states in closing report.

## CM / exit criteria

Requirements before implementation; one-sentence commits + `.sdoc` permalinks; push to origin; stop when only owner hardware, licensed PDFs, or independent reviewer remain.
