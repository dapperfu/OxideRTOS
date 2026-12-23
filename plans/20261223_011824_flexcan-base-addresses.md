# FlexCAN base addresses

## Problem

`oxidertos-hal/src/flexcan.rs` places FLEXCAN_1 at 0xFBEC_0000 and
FLEXCAN_2 at 0xFFED_0000. NXP's `MPC5744P.h` (DEVKIT-MPC5744P examples)
has CAN_1 at 0xFFEC4000 and CAN_2 at 0xFFEC8000. FLEXCAN_0 at 0xFFEC_0000
matches.

## Design

Set FLEXCAN_1 = 0xFFEC_4000 and FLEXCAN_2 = 0xFFEC_8000, citing the header.

## Questions (answered with defaults; the user said "Fix to NXP's header")

1. Change FLEXCAN_0? Default: no; it matches.
2. Audit other HAL bases now? Default: no; follow-up.
3. Add CAN to an example? Default: no; separate change.
4. Verify in QEMU? Default: build only; no image uses CAN_1 or CAN_2.
5. Check IMCR/pin mux for CAN1/CAN2? Default: no; board::can0 only.
6. Interrupt source numbers for CAN? Default: unchanged.
7. Keep the constants public? Default: yes.
8. Add a compile-time check against the header? Default: no.
9. Touch board.rs exports? Default: no.
10. Requirement change? Default: no.

## TODO

- [x] Save this plan to `plans/`
- [ ] Set FLEXCAN_1 and FLEXCAN_2 to the NXP header bases
