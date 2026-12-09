# OxideRTOS Product Status Checklist

Living engineering status and pre-certification gap checklist for **RTOS product code only** (`src/`, `include/`, `tests/`, `examples/`, `targets/`).

This document does **not** claim certification, compliance, DAL, ASIL, or SIL. It does **not** cover requirements-document approval, agent rules, or StrictDoc tooling.

Update checkboxes as feature completeness and verification change. Keep sections at capability level; do not turn this into a per-UID inventory.

**Done** means the capability is feature-complete in product code.  
**Implemented but unverified** means the feature surface exists but host/HIL evidence is thin or missing.  
**Remaining** means not feature-complete or not yet proven in code/verification work (unordered).

---

## How to use

1. When a capability becomes feature-complete, move it to **Done** (or check it there).
2. When host or HIL tests cover a previously thin area, move it out of **Implemented but unverified**.
3. When new product work opens a gap, add it under **Remaining** or **Implemented but unverified**.
4. Keep the **Primary hardware path** and **Pre-certification gap summary** current.

---

## Done (feature-complete)

- [x] Kernel crate scaffolding (`no_std` Rust library, module layout)
- [x] Adaptation parameters taken from `FreeRTOSConfig.h` / `config.rs`
- [x] Public kernel types and constants (C-facing type surface)
- [x] Bounded-time heap allocation / free
- [x] Host `x86_64` context switch (no host OS scheduler)
- [x] PowerPC e200 / DEVKIT context-switch port pieces (`port.rs`, `port_e200.s`, target JSON, linker script)
- [x] Application / verification hooks path for host checks (feature-gated; `qualified` omits defaults)
- [x] Scheduler core with hard-real-time-oriented delay structure (ready lists, delay trie)
- [x] Task create and core scheduler services (delay, yield, suspend/resume, priority, delete, start/end)
- [x] Queue create/send/receive surface (including queue-set APIs in code)
- [x] Semaphore / mutex surface built on queues
- [x] Event groups surface
- [x] Task notifications surface
- [x] Stream and message buffer surface
- [x] Software timer surface (timer task / command path present)
- [x] FreeRTOS-named C headers under `include/`
- [x] Host boot smoke: one task runs and scheduler returns
- [x] Host behavior smoke suite (delay, preemption/cooperative create, critical section, equal-priority slice, queue, event, notify, one-shot timer, suspend/resume, delay-until, priority, delete)
- [x] Host example: start and stop scheduler
- [x] DEVKIT-MPC5744P RGB LED blink example driven by OxideRTOS delays

---

## Implemented but unverified

Feature-complete (or largely present) in product code, with little or no dedicated host/HIL evidence beyond smoke coverage of related areas.

- [ ] Binary / counting / mutex / recursive-mutex take-give paths (beyond queue smoke)
- [ ] Queue sets end-to-end behavior
- [ ] Most FromISR variants (queue, semaphore, event, notify, buffer, timer)
- [ ] Stream buffer and message buffer breadth (create/static, send/recv, trigger, ISR)
- [ ] Software timer command variants beyond one-shot start/callback
- [ ] Pend-function-call / timer-task edge cases
- [ ] Static-object create variants across tasks, queues, events, buffers, timers
- [ ] Task notification action variants beyond a single wake smoke test
- [ ] Event-group sync / clear / ISR set paths beyond a single wake smoke test
- [ ] Scheduler suspend-all / resume-all and tick-handler interactions under test
- [ ] Heap free-list / fragmentation behavior under stress (only bounded-step unit check today)
- [ ] `qualified` build path with application-supplied hooks (build flag exists; app integration unproven here)
- [ ] C application link against the Rust `rlib` / static archive on host and DEVKIT (headers exist; full C-app evidence thin)

---

## Remaining (not feature-complete / not proven)

Unordered. These are code and verification gaps, not a priority ranking.

- [ ] Hard-real-time timing guarantees as product behavior (preemption bounds, time-slice rules, WCET-oriented services, priority inheritance completeness)
- [ ] State and call-legality edge completeness (FromISR legality, suspend/timeout interactions, forbidden-call handling)
- [ ] Full IRS-style C-callable / FreeRTOS-name conformance hardening beyond types and existing entry points
- [ ] Qualified adaptation / alternate `FreeRTOSConfig.h` images exercised in product builds
- [ ] Host test breadth for the implemented-but-unverified object APIs above
- [ ] Full STP/STD HIL suite on DEVKIT-MPC5744P (remaining UIDs beyond `STD-TIME-001`, alternate configs, analyzer auto-scoring)
- [ ] WCET / memory-ceiling analysis artifacts that support timing and resource claims in code verification
- [ ] Production-grade bare-metal tick and interrupt integration on DEVKIT beyond the blink and first HIL case
- [ ] Independent human review / verification records for product artifacts (agent output is not independent verification)

---

## Primary hardware path: DEVKIT-MPC5744P

| Item | Status |
|------|--------|
| Custom target JSON + linker script | Present |
| e200 VLE context switch assembly | Present |
| `make devkit` / flash-oriented image pipeline | Present (development toolchain; not a certified build path) |
| RGB blink example using delays / tick | Present (feature-complete demo) |
| HIL qualification runner for STD-style cases | Scaffold + `STD-TIME-001` image path present; suite not feature-complete |
| Alternate config images for comparative timing | Override headers documented; Rust `CONFIG=` wiring not feature-complete |
| Logic-analyzer / GPIO pass-fail automation | GPIO channels present; scoring remains human (not automated) |

Checklist:

- [x] Board example builds on the DEVKIT product path
- [x] HIL scaffold (`hil/`, pin map, `make hil-build` / `hil-flash`, results layout)
- [x] First loadable case path: `UID=STD-TIME-001` (human-scored; not independently verified)
- [ ] HIL case harness feature-complete (full STD suite)
- [ ] Timing / analyzer scoring feature-complete on DEVKIT
- [x] Qualified (no default hooks) development image with app-supplied hooks (blink + HIL case)

---

## Pre-certification gap summary (engineering only)

Gaps that matter before any later independent assessment. This is **not** a claim that any standard objective is met or unmet as a formal finding.

1. **Verification independence** — Product tests and code were authored in the same development stream; independent review/verification is still required.
2. **HIL / STD execution** — Host smoke tests exist; DEVKIT HIL scaffold and `STD-TIME-001` image path exist; full STD suite execution and independent scoring do not.
3. **Timing evidence** — Scheduling structure aims at bounded work; WCET / comparative “does not grow” measurements on target are not in place.
4. **Trace density** — Many parent capabilities are marked; LLR-level and unmarked timing/state/adaptation areas still need code-side completion and markers as work lands.
5. **Interface conformance evidence** — Headers and many C entry points exist; unmodified C-callability and full symbol/header inspection evidence are incomplete.
6. **Tool qualification gates** — PowerPC / OpenSDA / e200 clang paths are development aids and must stay out of any certified build until planning and tool assessment say otherwise (`make qualified` does not invoke them).
7. **Feature completeness vs proof** — Large FreeRTOS-shaped surface is present; much of it remains in **Implemented but unverified** or **Remaining**.

---

## Snapshot basis

Drawn from the product tree and product commit history at the time this checklist was created (kernel modules, C headers, host tests, DEVKIT example/port). Revisit after each meaningful product commit and update the checkboxes.
