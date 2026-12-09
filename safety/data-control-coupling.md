# Data and control coupling analysis (engineering draft)

## Data coupling (selected)

| Producer | Data | Consumer | Integrity need |
| --- | --- | --- | --- |
| `xTaskCreate*` | TCB / stack | Scheduler | Lifetime and ownership |
| Queue send | Item bytes | Queue receive | Size and capacity |
| Notification | Notification value | Waiter | Index and action semantics |
| ICC send | Endpoint payload | ICC receive | Framing and ownership |
| Port prepare_stack | Initial SP | Context switch | Alignment and frame layout |

## Control coupling (selected)

| Caller | Callee | Restriction |
| --- | --- | --- |
| Task context | Blocking APIs | SSS-STATE-002 |
| ISR | FromISR APIs only | SSS-STATE-003 |
| Suspended scheduler | Deferred switches | SSS-STATE-004 |
| AMP instance A | Instance B objects | Only via ICC (SRS-AMP-003) |

Structural coupling coverage for MC/DC remains a verification objective with honest tooling limits.
