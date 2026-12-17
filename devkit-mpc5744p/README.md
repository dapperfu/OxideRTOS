# DEVKIT-MPC5744P RGB demo on OxideRTOS

All timing comes from the OxideRTOS tick (STM channel 0, `configTICK_RATE_HZ` = 1000):

- Red task: toggles every 500 ticks -> 1 Hz (`xTaskDelayUntil`)
- Blue task: toggles every 250 ticks -> 2 Hz (`xTaskDelayUntil`)
- Green task: each tick reads the ADC and drives a sigma-delta modulator, so the
  LED's average on-time is ADC / 4096

Untraced demo. Not part of the OxideRTOS requirements baseline or qualified build.

```
make          # -> target/target/release/image/devkit-mpc5744p.{elf,hex}
make flash    # program over OpenSDA
```

Needs `rustup toolchain install nightly --component rust-src` and `/opt/e200-toolchain`.
The app, HAL and kernel are Rust, merged with fat LTO and lowered to VLE by the e200 `llc`.
Reset/vector entry and the context switch are the repo's existing
`examples/devkit_mpc5744p_boot.s` and `src/port_e200.s`.

Assumptions to check on hardware: STM at 8 MHz (IRCOSC/2 after reset), LEDs on
PC11/PC12/PC13 active low, potentiometer on `ADC_1` channel 6 (`POT_ADC`/`POT_CHANNEL`).
