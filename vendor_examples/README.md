# vendor_examples: NXP DEVKIT-MPC5744P examples in Rust on oxidertos-hal

Rust ports of the C examples in
[DEVKIT-MPC5744P-Examples](/projects/DEVKIT-MPC5744P-Examples/examples), one per
folder, under the same `<group>/<name>`. The C example is the gold standard:
each port must do the same and pass the same SIL tests.

UNTRACED DEMO: not part of the OxideRTOS requirements baseline or qualified build.

## Layout

- `common.mk`, `target.json`: shared build (rustc bitcode, e200 `llc` with VLE, `lld`), the
  OxideRTOS boot file and linker script.
- `rt/`: memory primitives, panic handler, `enable_interrupts()`.
- `<group>/<name>/`: one crate per example, `make` builds
  `target/target/release/image/<bin>.elf`; `sil_stimulus.json` is the stimulus of the C
  example's `SIL.md`.
- `tools/sil_compare.py`: runs the C example's `qemu_test.py` and the NXP tree's
  `tests/sil_survey.py` (with the port's stimulus) on both images, each QEMU on a private
  vcan in its own network namespace, and compares verdicts, every pin and LED change
  (values in order, times within 1 ms) and the CAN traffic.

```text
git submodule update --init third-party/xcp-tools-rs
cd vendor_examples/applications/Buttons_Pot_CAN_MPC5744P && make
cd ../../.. && python3 vendor_examples/tools/sil_compare.py vendor_examples/applications/Buttons_Pot_CAN_MPC5744P
```

The comparison takes about 10 minutes per example (two 3 s lockstep surveys).

## Status

| Example | Port | qemu_test.py, C / Rust | SIL survey | Result |
|---------|------|------------------------|------------|--------|
| applications/Buttons_Pot_CAN_MPC5744P | done | 9 pass / same 9 pass | same changes on all 11 signals, 300 frames 0x120 each | EQUIVALENT |
| applications/LED_Blink_XCP_MPC5744P | done, on OxideRTOS | 18 pass / same 18 pass | same changes on all 11 signals, first changes within 1 ms | EQUIVALENT |
| applications/Turn_Signal_MPC5744P | done | 29 pass / same 29 pass | same changes on all 13 signals, 30 frames each on 0x140 and 0x141 | EQUIVALENT |
| basics/Hello_World | done | no test | same changes on all signals | EQUIVALENT |
| basics/Hello_World_PLL | done | no test | same changes on all signals | EQUIVALENT |
| basics/Hello_World_PLL_Interrupt | done | no test | same changes on all 12 signals | EQUIVALENT |
| basics/Hello_World_FreeRTOS | done, on OxideRTOS | no test | same changes on all signals | EQUIVALENT |
| basics/Blink5 | done, on OxideRTOS | no test | same changes on all 13 signals | EQUIVALENT |
| basics/TickBench | done (tick1k variant), on OxideRTOS | no test | same changes on all signals | EQUIVALENT |
| basics/Heartbeat | done, on OxideRTOS | no test | same changes on all 11 signals, 336 frames each, same frames in the same order | EQUIVALENT |
| basics/Heartbeats-cursor | done, on OxideRTOS | no test | same changes on all 14 signals, 332 frames each, same frames in the same order | EQUIVALENT |
| basics/HeartBeatCAN | done, on OxideRTOS | no test | 300 ms window (see below): same changes on all 7 signals, same 11 frames on 0x100-0x103 | EQUIVALENT |

sil_compare.py runs the C ELF committed in the NXP repository (`--c-elf` runs another). The Buttons_Pot_CAN_MPC5744P C image was rebuilt in the NXP repository (ccfb91f) because the old one linked a Book E memset that the VLE-only core cannot run; against it the port is EQUIVALENT, with all 9 qemu_test.py checks passing on both.

The two `qemu_test.py` checks that fail fail on the C image too, on the current QEMU fork:
after the test sets the potentiometer to 4095, both images report 0. A probe showed the
QEMU ADC model readback is erratic (different values fail on different runs), so this is
in the model, not the ports.

Comparison pages: `docs/vendor/examples/index.html` lists every recorded comparison and links to one
page per example with the captured signals plotted (C above Rust), the CAN frames, the qemu_test.py
verdicts and the justification. The records behind them are in `records/<group>/<name>/`;
`tools/compare_page.py` and `tools/index_page.py` regenerate the pages, and
`tools/sil_compare.py --recheck records/<group>/<name>` re-judges a record. With full traces the
comparison is frame by frame and change by change, in order.

Heartbeat and Heartbeats-cursor: at 2000 ms the 1 s task (0x104) and the 2 s task (0x105), both
priority 2, wake on the same tick. FreeRTOS readies same-tick waiters in the order they blocked, so
0x105 goes first. OxideRTOS readied them last-blocked first until SRS-TIME-011 and its fix (a tail
pointer on each wake list); the records were taken again after it and match frame by frame.

HeartBeatCAN: the C image runs a tickless FreeRTOS fork that idles in `wait` until an STM_0 compare.
Under the QEMU fork's instruction counting its virtual clock crosses that idle slowly (about 0.25 ms of
STM_0 per second of wall time on a loaded host), so its comparison covers 300 ms, run with
`--ms 300 --survey-timeout 10800`. The C build does not clock PIT_0; the port clocks it for the
OxideRTOS tick. Its green LED is the eTimer_0 channel 5 output; finding that pad undriven exposed wrong
eTimer, CTU, FlexPWM and ADC_0/2/3 base addresses in oxidertos-hal, now matching NXP's MPC5744P.h.

FromISR on the target: OxideRTOS marks only its tick handler as interrupt context, so a FromISR call
from another handler fails. The ports that need one (Heartbeat's TX completion, HeartBeatCAN's ADC
notification) poll the flag in their task instead.

## Porting notes

- Hardware is set up in the C order, through the HAL; registers the HAL lacked were added to
  it (ADC calibration, analog pads, GPDO readback, SARADC divider, NXP CAN timing, run
  configuration gating). Two HAL table bugs were fixed on the way: the SIUL2 PUS/PUE bits and
  eight MC_ME PCTL numbers.
- The XCP server is the Rust `xcp-server` from `third-party/xcp-tools-rs`, same protocol and
  sizes as the C server; measurements keep the C names, so `qemu_test.py` finds them with nm.
- A2L files: `make` writes `<bin>.a2l` beside the HEX when the image has an `xcp_symbols` section and `xcp-a2l` (xcp-tools-rs) is on PATH or set in `XCP_A2L`; `make a2l` fails without it. The build keeps no DWARF, so types come from variable sizes and one-byte flags get a 0-255 range where the C A2L has 0-1.

Turn_Signal_MPC5744P: its qemu_test.py logged LINFlexD_0 while the example writes on LINFlexD_1; with that fixed in the NXP repository (2026-12-23) all 29 checks pass on the C image and the port.
