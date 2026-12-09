# Owner verification import — DEVKIT-MPC5748G

@relation(LLR-PORT-002-05)
@relation(SRS-PORT-002)

Owner-side flash, debug, and HIL procedures for the three independent images.
Agent hosts without the board must not invent pass results.

## Physical status

**BLOCKED** — no DEVKIT-MPC5748G attached on the agent path; no owner import
artifacts present under `results/` yet.

| Artifact | Path | Status |
| --- | --- | --- |
| Flash procedure | `flash-procedure.md` | Written; execution BLOCKED |
| Debug procedure | `debug-procedure.md` | Written; execution BLOCKED |
| HIL procedure | `hil-procedure.md` | Written; execution BLOCKED |
| Owner results | `results/` | Empty → treat as BLOCKED |

## Import rule

1. Owner runs the procedures on real hardware.
2. Owner drops logs, hex checksums, and HIL notes into `results/`.
3. Importers record the source revision and mark missing files BLOCKED.
4. Never rewrite a BLOCKED cell to PASS without an imported artifact.
