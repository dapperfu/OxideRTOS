# Safety-oriented kernel configuration profile (engineering)

| Parameter | Safety-oriented value | Notes |
| --- | --- | --- |
| `configNUMBER_OF_CORES` | 1 for single-core profile; documented N for SMP | Single-core remains supported |
| `configUSE_PREEMPTION` | 1 | Fixed-priority preemptive |
| `configSUPPORT_STATIC_ALLOCATION` | 1 | Required |
| Dynamic allocation after scheduler start | Not depended upon | SRS-ADP-006 |
| `configUSE_MUTEXES` | 1 | Priority inheritance |
| Tickless idle | Off unless separately analyzed | Timing complexity |
| Default hooks in qualified build | Omitted (`qualified` feature) | Application supplies hooks |

This profile is an engineering configuration, not a certified configuration.
