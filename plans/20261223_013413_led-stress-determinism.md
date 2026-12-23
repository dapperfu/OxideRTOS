# LED stress and determinism example

## Goal

A second DEVKIT-MPC5744P example that pushes how fast the D7 LEDs can
toggle and shows how deterministic OxideRTOS timing is, measured in QEMU
through the SIL harness (virtual-time OBSERVE events, 1 ns resolution).

## Design

`devkit-mpc5744p/src/bin/led_stress.rs`, one layer per LED:

- Red: highest-priority task, toggles every kernel tick with
  `xTaskDelayUntil(.., 1)`: 500 Hz. Measures tick-to-task wake jitter.
- Green: STM channel 1 compare interrupt, INTC priority above the tick,
  toggles every 10 us (50 kHz) with no kernel call. Measures interrupt
  latency jitter, including time the kernel holds MSR[EE] clear.
- Blue: lowest-priority task, every 10 ms a burst of 200 back-to-back
  toggles. Measures the raw GPIO toggle rate and shows preemption gaps.

`devkit-mpc5744p/tools/led_stress_sil.py`: starts `qemu-system-e200` with
a SIL chardev (free mode, `-icount shift=2`, 4 ns per instruction, about
the 200 MHz core), collects LED OBSERVEs for a span of virtual time,
prints per-LED edge count, half-period min/mean/max/stddev and peak
jitter against the nominal value. Exit status 1 if a limit given on the
command line is exceeded.

Results go in `devkit-mpc5744p/README.md`.

## Questions (answered with defaults)

1. Kernel tick rate? Default: unchanged 1 kHz; red is bounded by it.
2. Green ISR period? Default: 10 us; a constant in the example.
3. Green INTC priority? Default: 2, above the tick (1).
4. Allow nesting (green preempting the tick ISR)? Default: no; the boot ISR runs with EE clear, and the measured jitter shows it.
5. Blue burst size and period? Default: 200 toggles every 10 ms.
6. icount shift? Default: 2 (4 ns/insn).
7. Measurement span? Default: 1 s virtual, skipping the first 10 ms.
8. Pass/fail limits? Default: optional `--max-jitter-ns` per LED; no limit by default.
9. Run in the SIL window as well? Default: it runs there; the numbers come from the script.
10. Hardware validity? Default: QEMU numbers only; no cycle-accurate claim.
11. Add to `make`? Default: built with `make BIN=led_stress`.

## TODO

- [x] Save this plan to `plans/`
- [x] Write the led_stress example
- [ ] Write the SIL measurement script
- [ ] Run it in QEMU and record the results in the README
