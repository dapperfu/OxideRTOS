# NXP DEVKIT-MPC5744P examples in Rust on oxidertos-hal

## Goal

Re-do the NXP C examples of `/projects/DEVKIT-MPC5744P-Examples/examples/`
in Rust, built on `oxidertos-hal`, under `vendor_examples/<group>/<name>/`
(e.g. `vendor_examples/applications/Buttons_Pot_CAN_MPC5744P`). Each port is
functionally identical to its C original, which is the gold standard, and
runs the same SIL tests: the example's own `qemu_test.py` and
`tests/sil_survey.py` with the stimulus of its `SIL.md`.

This plan covers the shared scaffolding and the first port,
Buttons_Pot_CAN_MPC5744P. Later examples each get their own plan.

## Design

- `vendor_examples/target.json`, `vendor_examples/common.mk`: the build of
  `devkit-mpc5744p` (rustc bitcode -> e200 llc +vle -> lld), the OxideRTOS
  boot file and linker script, for any example crate.
- `vendor_examples/rt`: shared no_std crate: mem primitives, panic handler,
  `enable_interrupts()` (wrteei 1 in `rt/irq.s`).
- One crate per example: `Cargo.toml`, `Makefile` (includes common.mk),
  `src/main.rs`, `README.md`. Bare metal like the C original (no RTOS when
  the C example has none).
- HAL additions where the C example needs a register sequence the HAL lacks,
  each its own commit: ADC calibration, SIUL2 analog pad, SARADC clock
  divider, FlexCAN `Timing` with the sample-mode bit.
- `vendor_examples/tools/sil_compare.py`: runs the example's `qemu_test.py`
  and `sil_survey.py` (same stimulus, private vcan) on the C ELF and the
  Rust ELF and compares: test verdicts, LED change sequences and levels,
  green PWM period, CAN 0x120 payload sequence.

## Buttons_Pot_CAN_MPC5744P, what must match

- 160 MHz PLL0, PBRIDGE 40 MHz, ADC clock PLL0/5.
- PIT_0 ch0, 1569 counts (255 steps per 10 ms), INTC priority 10: software
  PWM on green, duty latched at step 0; 10 ms tick.
- Buttons SW1/SW2 debounced (two equal samples), SW1 toggles blue, SW2 red.
- ADC_1 ch6 calibrated, continuous scan, raw 0..4095; duty = raw >> 4.
- CAN0 500 kbit/s (CTRL1 0x04DB0086 timing), MB0 0x120 DLC 4 every 10 ms
  (busy -> abort and replace), MB1 XCP tx (waits 2 ticks, failure ends the
  session), MB4 XCP rx 0x7E0.
- XCP: station "Buttons_Pot_CAN_MPC5744P", CTO/DTO 8, DAQ 2/16/64, event
  "10ms", timestamp ticks * 10000 us, memory SRAM + local DMEM rw, flash ro.
  Measurements button1, button2, led_blue, led_red, potentiometer (u16),
  led_green_duty, symbol names as in C.

## Questions (answered with defaults)

1. Folder name? The request says both `examples_vendor` and `vendor_examples`; default: `vendor_examples`, the full path given.
2. Repository? Default: OxideRTOS root.
3. RTOS or bare metal? Default: as the C example (this one: bare metal main loop).
4. Port order after this one? Default: applications, then communication, analog, timers, system, safety, basics.
5. "Same SIL testing" when the C original fails a check? Default: the port must give the same verdicts; differences are reported, not hidden.
6. Timing tolerance between C and Rust edges? Default: 1 ms, the lockstep quantum; sequence and levels exact.
7. XCP server? Default: the Rust xcp-server from the submodule (same protocol as the C one).
8. A2L files? Default: not generated (no DWARF from this pipeline); tests read addresses with nm, as qemu_test.py does.
9. PLL1 setup of the C code (unused for SYSCLK)? Default: not replicated.
10. FlexCAN self-reception and individual vs global mask? Default: HAL behaviour (no self reception, individual mask) as it filters the same frames.
11. Copy the DBC file? Default: yes, unchanged.
12. Keep the C example's `qemu_test.py` in the port? Default: no copy; the compare tool runs the original.

## TODO

- [x] Save this plan to `plans/`
- [ ] vendor_examples scaffolding builds an image
- [ ] HAL additions for the example
- [ ] Buttons_Pot_CAN_MPC5744P port
- [ ] sil_compare.py; C and Rust give the same results
- [ ] README with the results
