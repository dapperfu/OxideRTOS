# Owner evidence import path

## Requirement

`SRS-VER-005`, `LLR-PORT-002-05`.

## Layout

| Path | Content |
| --- | --- |
| `verification/owner/flash/` | Flash programming logs and HEX checksums |
| `verification/owner/hil/` | HIL / analyzer captures |
| `verification/owner/wcet/` | Measured timing CSVs compared to analysis |
| `verification/owner/mcdc/` | Optional target MC/DC imports |

## Rules

1. Do not invent physical evidence.
2. Missing imports remain **BLOCKED**.
3. Each imported file names the software revision (git SHA) and STD case UID when applicable.
4. Agent-authored stubs are not owner evidence.

## MPC5748G

See also `verification/owner/mpc5748g/` for flash/debug/HIL procedures.
