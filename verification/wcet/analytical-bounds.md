# Analytical WCET package

## Requirement

`SRS-VER-003`.

## Enumerated timing-critical operations

| Operation | Capacity / loop bound | Conservative bound (assumption) |
| --- | --- | --- |
| Ready-task selection (`pick_for_core`) | At most `configMAX_PRIORITIES` priority bands; within a band at most `ready_len[prio]` nodes | O(P + N_ready) pointer walks; host steps recorded in `pick_steps` |
| Tick wake scan | Due list for one tick; each woken task once | O(W) where W is wake count at that tick |
| Time-slice rotate | Constant remove+add on current ready band | O(1) list splice |
| Multicore critical enter | At most `OXIDE_MC_CRIT_MAX_SPINS` (1024) CAS attempts | Bounded failure path; see `reference/smp-contention-bound.md` |
| IRQ mask / critical nest | Nest counter updates | O(1) |
| Mutex priority inheritance | Walk waiters at mutex priority band | O(N_waiters) under stated queue length limits |
| Queue send/receive | Copy `item_size` bytes; waiter unlink | O(item_size + N_waiters) |
| IPI request/take | Atomic counter update | O(1) |

## Assumptions

- `configMAX_PRIORITIES` and object population limits remain the adaptation values under analysis.
- No unbounded application hooks inside the measured kernel interval (hooks are application time).
- Multicore contention respects the documented spin bound or fails closed.
- These bounds are analytical and are not absolute WCET proofs.

## Object-code note

Critical Rust paths should be inspected at the object level for the selected target build; host x86_64 inspection does not replace e200/ARM/RISC-V object inspection.
