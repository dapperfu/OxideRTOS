# Owner HIL procedure — DEVKIT-MPC5748G

@relation(LLR-PORT-002-05)
@relation(SRS-PORT-002)

## Scope

Hardware-in-the-loop checks for bring-up configurations in
`targets/mpc5748g-configs.md`. Timing and GPIO specifics await the DEVKIT
user guide (BLOCKED manual).

## Cases

| ID | Configuration | Pass idea (owner) |
| --- | --- | --- |
| HIL-5748G-1 | z4a alone | Boot marker visible; park loop stable |
| HIL-5748G-2 | Dual-z4 SMP | Both z4 cores alive after release; no z2 migration |
| HIL-5748G-3 | z2 AMP | z2 marker at shared `+0x8`; ICC smoke with z4a |
| HIL-5748G-4 | Concurrent SMP+AMP | z4 SMP domain + z2 AMP peer via ICC |
| HIL-5748G-5 | 3-instance AMP | Three markers; pairwise ICC without shared ready lists |

## Steps

1. Select a case; flash matching images.
2. Power cycle; capture UART/ITM/GPIO as instrumented by the owner.
3. Exercise ICC endpoints per `targets/mpc5748g-shared-memory-icc.md`.
4. Store raw captures under `results/hil-<case>-<date>/`.
5. If hardware or secondary release is unavailable, create
   `results/hil-BLOCKED.txt` and leave evaluation BLOCKED.

## Current physical status

**BLOCKED** — no HIL captures imported; secondary-core release manuals missing.
