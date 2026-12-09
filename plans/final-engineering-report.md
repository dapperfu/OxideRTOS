# OxideRTOS final engineering report (execution snapshot)

Date: 2026-12-08. Branch: `cursor`. This report records actual evidence. It does **not** claim certification, compliance, DAL, ASIL, or SIL.

## 1. Implemented capabilities

- Portable FreeRTOS-named Rust kernel (tasks, queues, semaphores/mutexes, events, notifications, timers, stream/message buffers, heap, hooks).
- Host x86_64 context switch; PowerPC e200 DEVKIT-MPC5744P port; Cortex-M4F and RV32IMAC cooperative ports.
- Multicore helpers: affinity masks, core id, IPI request counters, AMP ICC endpoints (`src/kernel/multicore.rs`, `include/oxide_multicore.h`).
- C/C++ header surface under `include/` plus ABI smoke syntax checks.
- Requirements expanded for multicore/ports; agent rules allow controlled `reqs/` edits.

## 2. Remaining feature gaps

- Full SMP scheduler integration into ready-lists (helpers exist; global SMP scheduler not feature-complete).
- Full FreeRTOS SMP API naming parity (affinity setters/getters beyond Oxide helpers).
- MPC5748G image layout / secondary core bring-up.
- Cortex-M7/M33/M0+ and RV32 FP / RV64GC ports (requirements exist; code not complete).
- MPU programming implementation beyond documented integration points.
- Exhaustive FreeRTOS API inventory still shows many macros/symbols missing or unverified.

## 3. Implemented but unverified

- Many FromISR and static-create paths beyond new host object/buffer tests.
- Physical DEVKIT timing / HIL.
- Multicore physical and QEMU e200 execution.
- Priority-inheritance stress and deadlock scenarios.

## 4. FreeRTOS API parity

- Baseline: V11.3.3 commit `89592801dd8b73329a7583719b7e3567b50910e5`.
- Inventory: `reference/freertos-api-parity-matrix.md` (heuristic; includes config macros).
- Behavioral differential suite vs FreeRTOS: not completed.

## 5. Supported processor / configuration matrix

| Target | Build status | Physical evidence |
| --- | --- | --- |
| x86_64 host | PASS tests | N/A (host) |
| DEVKIT-MPC5744P e200 | `make devkit` PASS (ELF+HEX) | Agent: no serial device; flash BLOCKED from agent |
| thumbv7em-none-eabihf | `cargo check` PASS | Board unconfirmed |
| riscv32imac-unknown-none-elf | `cargo check` PASS | Board unconfirmed |
| MPC5748G | Requirements only | UNCONFIRMED / BLOCKED |
| QEMU e200 | — | BLOCKED (`/projects/qemu` absent) |

## 6–8. Requirements / source / verification traceability

- StrictDoc SSS/SRS/IRS/STD updated for multicore/ports; export validates.
- `@relation` markers present widely; statement-level completeness incomplete.
- Host tests: boot, behavior (14), objects (8), buffers (2), multicore unit (2) — PASS.
- Independence: open (no designated independent reviewer).

## 9. Structural coverage

- Tarpaulin/MC/DC campaign not completed in this execution.
- Do not equate host branch coverage with MC/DC.

## 10–11. Timing / stack / safety analyses

- Drafts under `safety/`: FMEA, FTA, FFI, DFA, coupling, WCET/stack, multicore interference, fault propagation, tool gaps.
- WCET numbers: not established as proven bounds.

## 12–17. Anomalies, references, tools, physical, independence, tool qualification

- Normative DO-178C / ISO 26262 PDFs absent → assurance clause citation BLOCKED (`reference/README.md`).
- Toolchains unqualified; documented in `reference/toolchain-pins.md` and `safety/tool-qualification-gap.md`.
- Physical verification limitations as in matrix above.
- Agent work is not independent verification.

## 18. Git commits and push status

- Work pushed to `origin/cursor` during execution (through C ABI / port / multicore commits). See `git log origin/cursor`.

## 19. Remaining assurance objectives

- Independent review/confirmation.
- Tool qualification.
- Physical HIL / WCET / MC/DC evidence.
- Clause-accurate DO-178C / ISO 26262 assessment (blocked on normative PDFs).

## 20. Recommended next actions

1. Obtain normative standards into `reference/` under license.
2. Restore `/projects/qemu` e200 branch or accept prolonged QEMU BLOCKED.
3. Complete SMP ready-queue integration and FreeRTOS affinity API names.
4. Owner-run DEVKIT flash + timing capture; attach evidence with revision pins.
5. Designate independent reviewer; keep agent drafts separate.
6. Expand STD automation and coverage with honest MC/DC tooling evaluation.
