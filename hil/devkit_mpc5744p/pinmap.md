# DEVKIT-MPC5744P HIL pin map

<!-- @relation(SRS-TIME-001) Analyzer channels for the STD-TIME-001 case. -->

SIUL2 GPIO pads used by the harness. Pads **43–45** remain the user RGB LEDs
(blink example) and are not HIL analyzer channels.

| STP channel | Role | SIUL2 pad | Notes |
|-------------|------|-----------|--------|
| CH0 | Stimulus | 36 | Port C pad 4 |
| CH1 | Low-priority task | 37 | Port C pad 5 |
| CH2 | High-priority task | 38 | Port C pad 6 |
| CH3 | Tick hook | 39 | Port C pad 7 |

Drive: GPIO output, full drive (`MSCR` with OBE). Levels are **active high** for
analyzer readability (unlike the active-low LEDs).

Wire these pads to analyzer channels 0–3 in that order. Confirm the DEVKIT
header pin for each pad on your board revision before the first capture; update
this table with connector pin IDs when measured.
