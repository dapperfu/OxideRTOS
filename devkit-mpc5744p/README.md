# DEVKIT-MPC5744P RGB demo (pure Rust)

- Red LED: 1 Hz blink
- Blue LED: 2 Hz blink
- Green LED: brightness = potentiometer ADC value (12-bit software PWM, ~1.95 kHz)

Untraced demo. Not part of the OxideRTOS requirements baseline or qualified build.

```
make          # -> target/target/release/image/devkit-mpc5744p.{elf,hex}
make flash    # program over OpenSDA
```

Needs `rustup toolchain install nightly --component rust-src` and `/opt/e200-toolchain`.
rustc has no VLE backend, so the build emits LLVM bitcode and lowers it with the
e200 `llc`. The reset code is pre-encoded VLE words inside `src/main.rs`.

Assumptions to check on hardware: STM at 8 MHz (IRCOSC/2 after reset), LEDs on
PC11/PC12/PC13 active low, potentiometer on `ADC_1` channel 6 (`POT_ADC`/`POT_CHANNEL`).
