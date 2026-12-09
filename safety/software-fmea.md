# Software FMEA (engineering draft)

Status: Draft / not independent / not a safety case.

Scope: OxideRTOS portable kernel and architecture ports as a reusable software item.

| ID | Function | Failure mode | Local effect | System effect (integrator-dependent) | Detection | Mitigation / requirement trace |
| --- | --- | --- | --- | --- | --- | --- |
| FM-001 | Ready-task selection | Wrong priority chosen | Lower-priority task runs | Deadline miss | Host/HIL scheduling tests | SRS-PREC-001, SSS-HRT-001 |
| FM-002 | Delay wake | Task wakes early | Premature execution | Timing hazard | Delay tests | SRS-TASK-005, SSS-STATE-002 |
| FM-003 | Mutex inheritance | Inheritance not applied | Unbounded inversion | Priority inversion hazard | Mutex/inheritance tests + analysis | SRS-SAF-001, SSS-SAF-001 |
| FM-004 | Context restore | Register not restored | Corrupted task state | Memory/control corruption | Port tests, assembly review | SRS-PORT-001/003/004, SRS-ENV-001 |
| FM-005 | FromISR misuse | Blocking API in ISR | Deadlock / hang | Loss of interrupt service | State legality tests | SSS-STATE-003 |
| FM-006 | Queue overflow | Lost message without detection | Stale data | Incorrect actuation | Queue full return paths | SRS-QUEUE-* |
| FM-007 | Heap after start | Fragmentation / unbounded walk | Timing growth | HRT claim false | Bounded heap design | SSS-QUAL-006, SRS-ADP-006 |
| FM-008 | AMP ICC | Lost/invalid cross-core message | Peer desync | Partition interference | ICC tests | SRS-AMP-002, SSS-MC-006 |
| FM-009 | Affinity/migration | Task on incompatible core | Illegal instruction / wrong context | Core fault | Migration guards | SRS-MC-004, SSS-MC-003 |
| FM-010 | Stack overflow | Stack paint overwritten | Silent corruption | Unpredictable behavior | configCHECK_FOR_STACK_OVERFLOW, hooks | SRS stack requirements |

Assumptions: fixed-priority scheduling; static-first safety-oriented configuration; integrator supplies safe state on fault hooks.
