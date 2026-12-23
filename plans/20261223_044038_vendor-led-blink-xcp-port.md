# Rust port of LED_Blink_XCP_MPC5744P on OxideRTOS

## Goal

Port NXP's `examples/applications/LED_Blink_XCP_MPC5744P` (FreeRTOS, XCP on
CAN) to `vendor_examples/applications/LED_Blink_XCP_MPC5744P`, on
oxidertos-hal and OxideRTOS in place of FreeRTOS. The C image is the gold
standard: same `qemu_test.py` verdicts and same `sil_survey.py` observations,
checked with `vendor_examples/tools/sil_compare.py`.

## What must match

- 160 MHz PLL0; peripheral clocks PIT_0, FlexCAN_0, ADC_1 on run config 1.
- Kernel tick 1 kHz from PIT_0 channel 0 (as FreeRTOS's port on the C side).
- Tasks: blink (every tick, priority idle+2), loop (10 ms, idle+1, buttons
  debounced, potentiometer, then XCP event "10ms"), xcp (idle+3).
- Parameters `blue_rate` 1000, `green_rate` 500, `red_rate` 250 (u32 ticks),
  `*_enabled` (u8, 1); rate 0 taken as 1; a disabled LED is off and lights at
  once when enabled again.
- Measurements `red_led`, `green_led`, `blue_led`, `button1`, `button2`
  (u8), `potentiometer` (u16), on event 0 "10ms" (10, unit 1 ms).
- LEDs active low, outputs driven off before OBE; buttons PF12/PF13 inputs.
- ADC_1 ch6 as in the C io.c (divider 5, calibration, continuous scan).
- CAN0 500 kbit/s NXP timing; XCP commands 0x7E0 on MB4, responses 0x7E1
  from MB8; station "LED_Blink_XCP_MPC5744P"; memory SRAM/DMEM rw, flash ro.

## Design

- `common.mk` gains `RTOS := 1`: also links `src/port_e200.s` and tracks the
  kernel sources.
- The xcp task owns the server and polls MB4 every tick; the loop task sets
  a flag after updating its inputs and the xcp task runs event 0 at its next
  tick, before the blink task of that tick. The sampled values are then those
  the C loop task sees, so no mutex is needed. (C receives by interrupt; the
  SIL does not observe that.)

## Questions (answered with defaults, user may override)

1. Port on OxideRTOS rather than bare metal? Yes: the C example is FreeRTOS.
2. Tick source PIT_0 (as C) rather than STM (OxideRTOS demos)? PIT_0.
3. XCP receive by interrupt and queue as C, or 1 ms polling? Polling; not
   observable by the SIL tests, and keeps the server single-owner.
4. Lock around the server (C uses a mutex)? Not needed with one owner.
5. DAQ timestamp: C uses tick*1000 us; same.
6. Several TX mailboxes (C uses 8)? One; a DAQ packet of this list fits one
   frame per event.
7. Stack overflow/malloc hooks lighting red and stopping, as C? Yes, fatal()
   drives red and spins.
8. Rate type u32 (TickType_t) and enables 1 byte, as C's ABI for the test? Yes.
9. Debounce count: same IO_DEBOUNCE_SAMPLES as C's io.h.
10. Kernel config differences (OxideRTOS config.rs, max priorities)? Use its
    defaults; only the three priorities above are needed.
11. A2L file? Not produced (no DWARF in this pipeline), as the first port.

## TODOs

- [x] Save this plan in `plans/`.
- [x] `common.mk`: optional RTOS link.
- [x] Port crate: Cargo.toml, Makefile, main.rs, stimulus.
- [ ] `sil_compare.py` result EQUIVALENT, differences fixed.
- [ ] README status row.
