# Multicore interference analysis (engineering draft)

| Mechanism | Risk | Control | Evidence status |
| --- | --- | --- | --- |
| Cross-core ready-list races | Wrong schedule | Multicore critical sections / ordering | Host unit helpers present; physical SMP BLOCKED |
| IPI loss | Delayed wake | `oxideRequestCoreReschedule` accounting | Model-level only |
| Cache incoherence on AMP buffers | Stale payload | Platform cache maintenance requirement | Documented assumption |
| Illegal ISA migration | Trap / silent wrong code | SRS-MC-004 refusal | Requirement + guard scaffolding |
| Lockstep dual-core counted twice | Double scheduling | SSS-LOCK-001 | Inspection |

MPC5748G physical confirmation: not available to the agent environment at draft time.
