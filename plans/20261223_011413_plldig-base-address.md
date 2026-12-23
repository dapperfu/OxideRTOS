# PLLDIG base address and PLL0DV layout

## Problem

On the SIL (`qemu-system-e200`, which models XOSC, PLLDIG and MC_ME) both
DEVKIT images stop in the DRUN mode switch: MC_ME logs that a clock source
of mode 3 never becomes stable. `oxidertos-hal/src/clock.rs` puts PLLDIG at
0xFFFB_0080, which is XOSC. NXP's `MPC5744P.h` (DEVKIT-MPC5744P examples)
has `PLLDIG` at 0xFFFB0100 and `XOSC` at 0xFFFB0080. The PLL0 dividers went
to XOSC, PLL0 kept invalid dividers and never locked. The same header gives
PLL0DV[RFDPHI1] as 4 bits at 30-27; the HAL shifts a 6-bit field by 25.

## Design

- PLLDIG base 0xFFFB_0100.
- PLL0DV: RFDPHI1 `(x & 0xF) << 27`; RFDPHI, PREDIV and MFD unchanged.

## Questions (answered with defaults; the user said "Add PLLDIG model")

1. Add a PLLDIG model to the QEMU fork? Default: no; it already has one (e206bdeacf).
2. Fix FLEXCAN_1/FLEXCAN_2 bases (header: 0xFFEC4000, 0xFFEC8000) too? Default: no; separate change, noted.
3. Audit every HAL base against the header now? Default: no; follow-up.
4. Range-check the PLL settings in the HAL? Default: no.
5. Add a lock timeout? Default: no; hardware locks, and a hang is easy to diagnose.
6. Change the SIL launcher to qemu-system-e200? Default: no; other repository, the user's call.
7. Reinstall /opt/e200-toolchain QEMU? Default: no; needs root.
8. Keep 200 MHz from the 40 MHz crystal? Default: yes.
9. Verify with the fork's build/qemu-system-e200 and the SIL's -icount shift=4? Default: yes.
10. Requirement change? Default: no.

## TODO

- [x] Save this plan to `plans/`
- [x] Move PLLDIG to 0xFFFB_0100 and fix the PLL0DV RFDPHI1 field
- [x] Both DEVKIT images blink on qemu-system-e200 with -icount shift=4, no debugger

## Result

On the QEMU fork build (`build/qemu-system-e200`, -icount shift=4,sleep=off,
no debugger) rgb_blink and devkit-mpc5744p boot and blink for 20 s.
The installed /opt/e200-toolchain/bin/qemu-system-ppc predates the PLLDIG
model, and the current fork builds the board only into qemu-system-e200.
