# Vendor port: Turn_Signal_MPC5744P

## Goal

Port NXP's `examples/applications/Turn_Signal_MPC5744P` (FreeRTOS, CAN, UART, XCP) to Rust on oxidertos-hal and OxideRTOS in `vendor_examples/applications/Turn_Signal_MPC5744P`. The C example is the gold standard: its `qemu_test.py` verdicts and the SIL survey must match (`vendor_examples/tools/sil_compare.py` EQUIVALENT).

## C behaviour to reproduce

- Clocks: peripheral gating RUN_PC[0]=0, RUN_PC[1]=0xFE, PIT_0, FlexCAN_0, LINFlexD_1, ADC_1 on; `system160mhz`.
- io: LEDs PC11-13 active low, SW1 PF12 / SW2 PF13 inputs, ADC_1 ch6 continuous scan (PE12), debounce 10 equal samples at 1 ms.
- UART: LINFlexD_1 19200 8N1 with NXP's exact registers (LINCR1 0x81, UARTCR 0x01 then 0x33, LINFBRR 6, LINIBRR 260, LINCR1 0x80), PD9 TX, PD12 RX via IMCR[166]=2; banner line before the scheduler; one status line every 100 ms.
- CAN: FlexCAN_0 500 kbit/s (NXP timing), MB0 0x140, MB1 0x141, MB4 receives 0x7E0, MB8..15 XCP transmit; both status frames every 100 ms.
- Tasks: xcp (idle+4), io 1 ms (idle+3), app 10 ms (idle+2), can 100 ms (idle+2), uart 100 ms (idle+1). Tick PIT_0 ch0 1 kHz.
- Turn signal state machine (stalk, flasher, LED colours), calibrations and measurements exactly as main.c; XCP events "1ms" and "10ms".

## Design

- Same structure as the LED_Blink_XCP port: static tasks on OxideRTOS, the xcp task owns the `xcp-server` and polls MB4 every tick; io and app tasks set flags for events "1ms" and "10ms", which the xcp task runs.
- XCP transmit uses the first free buffer of MB8..15, as `can_send_any`.
- HAL additions: `linflexd::Uart::init_registers` with explicit divider registers (the computed fraction is 7, NXP writes 6), and `board::uart1` with the LINFlexD_1 pins.

## Questions (answered with defaults)

1. Port the CAN receive interrupt and queue? No: poll MB4 every tick, as LED_Blink_XCP (EQUIVALENT).
2. DAQ events from other tasks? Flags run by the xcp task at the next tick.
3. UART line format byte-for-byte? Yes.
4. Exact UART divider (6) rather than the HAL's computed 7? Yes, the C registers.
5. A2L? No, as the other ports.
6. GCC build variant? No.
7. Stack overflow / malloc hooks? fatal(), as main.c.
8. can_send waiting up to 5 ticks then dropping? Yes, same rule.
9. Where to put the shared turn-signal logic? In main.rs, one file like the C main.c.
10. Folder name? `vendor_examples/applications/Turn_Signal_MPC5744P`, bin `turn_signal`.

## TODOs

- [x] Save this plan to `plans/`
- [x] HAL: LINFlexD init with explicit divider registers, board::uart1
- [ ] Port: Cargo.toml, Makefile, main.rs; builds
- [ ] sil_compare.py EQUIVALENT
- [ ] README status row
