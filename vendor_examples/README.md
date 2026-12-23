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
| applications/Turn_Signal_MPC5744P | done | 27 pass, 2 fail / same 27 pass, same 2 fail | same changes on all 13 signals, 30 frames each on 0x140 and 0x141 | EQUIVALENT |

sil_compare.py runs the C ELF committed in the NXP repository (`--c-elf` runs another). The Buttons_Pot_CAN_MPC5744P C image was rebuilt in the NXP repository (ccfb91f) because the old one linked a Book E memset that the VLE-only core cannot run; against it the port is EQUIVALENT, with all 9 qemu_test.py checks passing on both.

The two `qemu_test.py` checks that fail fail on the C image too, on the current QEMU fork:
after the test sets the potentiometer to 4095, both images report 0. A probe showed the
QEMU ADC model readback is erratic (different values fail on different runs), so this is
in the model, not the ports.

## Porting notes

- Hardware is set up in the C order, through the HAL; registers the HAL lacked were added to
  it (ADC calibration, analog pads, GPDO readback, SARADC divider, NXP CAN timing, run
  configuration gating). Two HAL table bugs were fixed on the way: the SIUL2 PUS/PUE bits and
  eight MC_ME PCTL numbers.
- The XCP server is the Rust `xcp-server` from `third-party/xcp-tools-rs`, same protocol and
  sizes as the C server; measurements keep the C names, so `qemu_test.py` finds them with nm.
- No A2L files: this build keeps no DWARF.

Turn_Signal_MPC5744P: the two UART checks of its qemu_test.py fail on the C image and the port alike. The test logs QEMU's first serial port (LINFlexD_0), while the example writes on LINFlexD_1, the second.
