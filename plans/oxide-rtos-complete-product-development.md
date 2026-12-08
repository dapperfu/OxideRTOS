# OxideRTOS Complete Product Development Plan

## Current baseline (as of planning)

- Product: `no_std` Rust crate `oxide_rtos` (~6.5k LOC), FreeRTOS-named C ABI (~119 `extern "C"` symbols), host x86_64 + DEVKIT-MPC5744P e200 VLE port.
- Requirements: SSS/SRS/IRS/STP/STD StrictDoc tree (~171 shalls, ~142 STD cases); **all Draft**; single-core allocated (`configNUMBER_OF_CORES = 1`); no MPU; thin multicore coverage.
- Trace: ~177 `@relation` markers, mostly SRS/IRS/LLR; file/function density incomplete vs statement-level goal.
- Verification: host smoke (`tests/boot.rs`, `tests/behavior.rs`); no HIL harness; DEVKIT blink example present.
- Toolchain: `/opt/e200-toolchain/` (hyphen); nightly Rust for DEVKIT; **no** `/projects/qemu/` checkout; **no** `reference/` directory.
- FreeRTOS: latest stable remains **V11.3.3** / short SHA `8959280` (confirm full SHA at freeze).
- Git: branch `cursor` @ `fc4e1e0`; remote `origin` → `git@github.com:dapperfu/OxideRTOS.git`; **preserve** unstaged `Makefile` flash/HEX/OpenSDA changes as a separate atomic change after requirements.
- Policy conflict: `CLAUDE.md` still forbids `reqs/` edits; this plan supersedes that for controlled requirements work.

## Governing decisions (locked)

| Item | Decision |
| --- | --- |
| Requirements | Editable under change control; always committed before implementation |
| Commit grammar | Exactly one ≤8th-grade sentence + `Requirement:` GitHub `.sdoc` permalinks |
| Kernel | Independent Rust; FreeRTOS nomenclature; C ABI required |
| Allocation | Static primary; dynamic optional / off in safety profile |
| Scheduling | Deterministic fixed-priority first; no EDF unless later required |
| Targets | DEVKIT-MPC5744P primary; MPC5748G multicore; ARM M4F then M7/M33/M0+; RISC-V RV32IMAC then FP/RV64GC; x86-64 host |
| Safety drafts | Agent-authored FMEA/FTA/FFI/WCET/etc. as engineering drafts; independence open |
| Execution | Continuous through unblocked work; no mid-phase approval pauses |
| Claims | No certification/compliance/ASIL/DAL claims |

## Architecture (preserve; extend)

Keep portable kernel / port / minimal target split already present under `src/`, `targets/`, `examples/`. Do not restructure solely for aesthetics.

```mermaid
flowchart TB
  app[Application]
  api[Rust API and C ABI]
  kern[Portable kernel]
  port[Arch port]
  plat[Minimal platform]
  app --> api --> kern --> port --> plat
```

Multicore extension: single-core remains a configuration; SMP/AMP/het-AMP and ICC added behind portable interfaces; MPC5748G = z4 SMP domain + z2 AMP instance (exact core IDs from NXP refs when available).

## Commit and CM rules (immediate alignment)

1. Rewrite `CLAUDE.md` requirements section: controlled edits allowed; keep stop-conditions for ambiguity; forbid inventing system hazards.
2. Rewrite `.cursor/rules/git/commit-format.mdc` and reconcile related git rules to the one-sentence + permalink format. `.cursor/rules` is a submodule—commit rule changes in that submodule (or document if submodule push is blocked).
3. Create `AGENTS.md` pointing to the same CM/requirements rules (file currently missing).
4. Permalink pattern: `https://github.com/dapperfu/OxideRTOS/blob/<full-sha>/reqs/<file>.sdoc#Lstart-Lend` covering UID + STATEMENT. Bootstrap exception only for new root requirements in their creation commit.
5. Push each completed atomic commit to `origin` when remote accepts it; never force-push; never discard user Makefile work into unrelated commits.

## Phase 0 — Recover project state

- Read remaining `.cursor/rules/` (esp. requirements/StrictDoc), inspect product tree, run `cargo test`, `make qualified`, and `make devkit` if toolchain present.
- Inventory blockers: missing `reference/`, missing `/projects/qemu/`, unconfirmed MPC5748G/ARM/RISC-V boards, normative standards absent.
- Treat `plans/project-status-done-and-remaining.md` as historical only—do not maintain as verification evidence.
- Resolve full FreeRTOS V11.3.3 commit SHA; freeze baseline in requirements.

## Phase 1 — Authoritative baselines

- Add `reference/` inventory listing required FreeRTOS docs, processor manuals, and standards; mark DO-178C/DO-330/DO-333/ISO 26262 parts `BLOCKED` if files absent (exact titles only—no invented clauses).
- Clone/read FreeRTOS-Kernel V11.3.3 (out-of-tree or under `reference/freertos/` as non-product reference); produce exhaustive **API parity matrix**.
- Pin toolchain: record rustc/nightly, `/opt/e200-toolchain/` clang/LLVM versions; note Rust-to-e200 path (custom target JSON + clang bitcode/llc)—tool qualification gap remains open.
- Establish assurance applicability matrix: applicable / conditional / external / deferred / `BLOCKED`.
- Document requirement permalink bootstrap procedure and CI gate sketches for StrictDoc parse, UID uniqueness, commit message shape.

## Phase 2 — Repair and expand requirements

Requirements-first commits (examples of coherent atomic req commits, not one mega-commit):

1. Policy/process: remove `reqs/` immutability; update agent instructions.
2. Multicore scope: revise `reqs/sss.sdoc`, `reqs/srs/adaptation_and_constraints.sdoc` and add SRS/LLR for SMP/AMP/het-AMP/ICC/affinity; **retain** valid single-core requirements as configuration-conditional.
3. Ports: allocate Cortex-M4F (`thumbv7em-none-eabihf`), RV32IMAC (`riscv32imac-unknown-none-elf`), x86-64 host, e200/MPC5744P, MPC5748G multicore; later cores as subordinate requirements.
4. ABI/static-first/safety profile/fault handling/MPU-where-supported.
5. Verification method and acceptance criteria for each new shall; STD cases linked via Qualifies.
6. Validate StrictDoc; commit requirements before any matching code.

Do not write requirements that only rubber-stamp existing code. Orphan product behavior is either justified with real requirements, corrected, or removed.

## Phase 3–4 — Portable static kernel and API parity

Work from API inventory against current modules under `src/kernel/` and related files.

Priority order inside unblocked portable work:

1. Static resource paths complete and default for safety profile.
2. Scheduler/task lifecycle/timeouts/tick rollover/suspend-all completeness + host tests beyond smoke.
3. Notifications, queues, semaphores, mutexes (+ priority inheritance bounds), event groups, timers, stream/message buffers—each with requirements-preceded commits and STD-linked tests.
4. FromISR legality, invalid-handle/state, exhaustion, deterministic failure behavior.
5. Precise `@relation` markers (function/range) for every executable region touched.
6. Optional dynamic heap remains secondary; keep bounded heap but off/restricted after scheduler start in safety profile per updated requirements.

## Phase 5 — e200 / DEVKIT-MPC5744P

- Formalize toolchain path `/opt/e200-toolchain/` in requirements/docs.
- Land preserved Makefile HEX/`flash` via requirements for development programming aids, with explicit **not-a-certified-build** / tool-qualification gate language.
- Complete context switch, interrupt/tick integration, critical sections, register/SPE/FP rules as applicable; expand beyond blink example without HAL drivers.
- QEMU: if `/projects/qemu` remains absent, record `BLOCKED` for QEMU e200 evidence; continue host + document physical DEVKIT owner-side flash procedure.

## Phase 6 — Multicore

- Implement portable SMP (affinity, migration, IPI/reschedule, multicore critical sections, memory ordering) behind config.
- Implement AMP instances + static ICC (ownership, barriers, flow control, peer failure).
- MPC5748G: independent images preferred; z4-compatible SMP + z2 AMP; no illegal ISA migration. Hardware unconfirmed → implement + host/model tests; physical evidence `BLOCKED` until board confirmed.
- Lockstep = one logical core; platform assumptions documented.

## Phase 7 — Public ABI completion

- Rust-native API polish with FreeRTOS names + lint exceptions only for public symbols.
- C ABI + reproducible header generation/sync with `include/`; C and C++ caller examples; no panic across ABI; verify with real C/C++ builds on host (and target when available).

## Phase 8 — Architecture ports

1. Cortex-M4F `thumbv7em-none-eabihf` (FP context, NVIC priorities, privilege, MPU hooks, atomics).
2. Shared ARMv7E-M / later M7, M33, M0+ under separate requirements—no family-wide support claims.
3. RISC-V `riscv32imac-unknown-none-elf` with explicit privilege version, interrupt arch, timer; then FP/RV64GC profiles.
4. Strengthen x86-64 host port as verification architecture.

## Phase 9 — Optional features

Dynamic allocation (documented bounds), MPU integration where HW exists, diagnostics/trace hooks, safety-oriented config profile—each gated and verified independently.

## Phase 10 — Safety engineering drafts

Create substantive artifacts under a dedicated tree (e.g. `safety/` or `analysis/`) with requirements commits first for analysis obligations:

- Software FMEA, FTA, DFA, FFI, data/control coupling, temporal/spatial/shared-resource/multicore interference, stack/WCET/schedulability, fault propagation, tool qualification gap analysis.

Each draft states assumptions, traces mitigations to requirement UIDs, and is labeled **engineering draft / not independent / not a safety case**. No invented airbag/aircraft hazard allocations.

## Phase 11 — Verification and release baseline

- Expand STD execution on host; record PASS/FAIL/BLOCKED/NOT_RUN/NOT_APPLICABLE with revision/toolchain/target.
- Structural coverage (statement/branch); treat MC/DC as objective with honest tooling limits—do not equate LLVM branch coverage with MC/DC.
- Formal/model checking (Loom/Kani/Miri) where toolchain allows; document model≠binary gap.
- FreeRTOS differential tests where practical; intentional differences required.
- Final engineering report covering the mission report items; no compliance claims.

## Continuous CI gates (introduce incrementally)

StrictDoc parse/UID/fields/parents; `@relation` resolution; host build/test; qualified `no_std`/static build; commit message one-sentence + permalink resolve; missing evidence explicitly listed—not silently green.

## Hard blockers expected (do not stop other work)

- Normative DO-178C / ISO 26262 PDFs absent → assurance matrix cells `BLOCKED`.
- `/projects/qemu` missing → QEMU e200 evidence `BLOCKED`.
- MPC5748G / ARM / RISC-V boards unconfirmed → physical evidence `BLOCKED`; code+host/QEMU-when-available continue.
- Independent review undesignated → independence objectives remain open.
- Agent never marks own work as independent verification.

## Definition of done (execution stop)

Stop continuous autonomous work only when: all unblocked implementation and available verification are complete; traceability defects resolved for completed work; every remaining gap is explicitly documented with status; feature/verification/CM/assurance-readiness checklists are filled with **actual** evidence or explicit `BLOCKED`/`NOT_RUN`—never claimed certified.
