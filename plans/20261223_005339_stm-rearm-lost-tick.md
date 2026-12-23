# STM rearm lost tick

## Problem

`stm::rearm_periodic` (oxidertos-hal/src/stm.rs) reads CNT once, writes
CMP = now + period when late, then clears the flag. If more than one period
passes between the read and the write, CMP is behind CNT and the channel
does not match again until the 32-bit counter wraps. Under QEMU real-time
mode (STM about 45 MHz of host time, tick about 1.1 ms) host jitter does
this within seconds and the kernel tick stops. On the board a masked
section longer than one tick would do the same.

## Design

- Clear the flag before writing CMP, so a match after the write is kept.
- After the write, read CNT again. If CNT has reached CMP and the flag is
  not set, write CMP = CNT + period and check again.
- Keep the skip-ahead policy: missed periods are dropped, not replayed.

## Questions (answered with defaults; the user said "Fix the lost tick")

1. Replay missed ticks to the kernel or drop them? Default: drop (existing policy).
2. Bound the retry loop? Default: no; it ends once the write lands ahead of CNT, which takes one period of slack.
3. Also harden `set_compare`? Default: no; it is used once at start with CNT = 0.
4. Count skipped periods for diagnostics? Default: no.
5. Change the callers? Default: no; same signature.
6. Treat a period of 0 specially? Default: no; callers pass the tick length.
7. Prefer PIT over STM for the tick? Default: no.
8. Add a host unit test? Default: no; the HAL is register-only and has no host mock.
9. Verify with QEMU icount and real-time? Default: real-time, 20 s, both images.
10. Requirement change? Default: no.

## TODO

- [x] Save this plan to `plans/`
- [x] Re-check CNT after writing CMP in `rearm_periodic`
- [x] Both DEVKIT images blink for 20 s under QEMU real-time

## Result

Under QEMU real-time mode, rgb_blink and devkit-mpc5744p blink for 30 s
without freezing (PLL lock poll skipped by debugger).
