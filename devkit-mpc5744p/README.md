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

## led_stress: toggle rate and determinism in QEMU

`src/bin/led_stress.rs` gives each D7 LED one layer of timing to stress:

| LED | Source | Nominal |
|-----|--------|---------|
| Red | Highest-priority task, `xTaskDelayUntil(.., 1)` | toggle every 1 ms tick (500 Hz) |
| Green | STM channel 1 interrupt, INTC priority 2 (tick is 1), no kernel call | toggle every 10 us (50 kHz) |
| Blue | Lowest-priority task, 200 back-to-back toggles | a burst every 10 ms |

`tools/led_stress_sil.py` starts the QEMU fork's `qemu-system-e200` with the
SIL harness, collects every LED edge with its virtual time (1 ns resolution)
and prints the statistics. `--max-jitter-ns red=10000` and the like make it
fail on a limit.

```text
make BIN=led_stress
python3 tools/led_stress_sil.py            # 1 s of virtual time, about 1 min of host time
```

Result, 1 s of virtual time, `-icount shift=2` (4 ns per instruction):

| Measurement | n | min | mean | max | sd | worst deviation |
|-------------|---|-----|------|-----|----|-----------------|
| Red half-period (ns) | 999 | 993384 | 1000000.9 | 1007060 | 2738 | 7060 |
| Green half-period (ns) | 99999 | 8684 | 10000.0 | 10780 | 426 | 1316 |
| Blue burst start (ns) | 99 | 9999244 | 10000003.6 | 10000676 | 403 | 756 |
| Blue in-burst edge (ns) | 19900 | 28 | 30.2 | 460 | 31 | |

- Means are exact: no drift in the tick (STM compare re-armed from the last
  compare) or the 10 us interrupt.
- Blue's fastest edge is 28 ns, 7 instructions: a 16.6 MHz square wave from a
  read-modify-write of GPDO. Longer gaps in a burst are the green interrupt.
- Red's worst case is about 7 us, green's about 1.3 us; both include the time
  the kernel keeps MSR[EE] clear and the time each interrupt spends behind the other.

These are QEMU numbers: instructions take a fixed 4 ns, and there are no
caches, flash wait states or bus contention. They show the software's timing
structure, not the chip's.

## CAN switch frame and closed-loop test

The main demo sends one byte on CAN0 every 100 ms with standard ID 0x111:
bit 0 = SW1, bit 1 = SW2, 1 = pressed (next to the 0x4B3 heartbeat).

`tools/switch_can_sil.py` runs the demo in `qemu-system-e200` with the SIL
harness in lockstep and a candump log on the CAN bus. It presses the switches
through four states (none, SW1, SW2, both, then none again), runs 300 ms of
virtual time each, and checks the last 0x111 byte. Exit status 1 on a mismatch.

```text
make
python3 tools/switch_can_sil.py            # about 2 s of host time
```

Result: all five states match (00, 01, 02, 03, 00); 15 frames each on 0x111
and 0x4B3 in 1.5 s of virtual time.

## xcp_blink: LED blinking under XCP calibration

`src/bin/xcp_blink.rs` links the Rust XCP server (no_std) from the
`third-party/xcp-tools-rs` submodule into the image. Fetch it first with
`git submodule update --init third-party/xcp-tools-rs`.

- A 100 ms task blinks red at 0.5 Hz, blue at 1 Hz and green at 2 Hz. Green is
  200 ms on, 300 ms off: a 100 ms task cannot make 250 ms halves.
- XCP calibration parameters `red`, `blue`, `green` (`u8`, default 1): 0 turns
  that LED's blinking off and holds the LED off; non-zero blinks it. A write takes
  effect at the next 100 ms step; a re-enabled LED starts lit.
- Measurements `red_led`, `blue_led`, `green_led` (1 = lit) on event `100ms`.
- XCP on CAN0 at 500 kbit/s: commands 0x7E0, responses and DAQ 0x7E1, as the C
  example `LED_Blink_XCP_MPC5744P`. A 1 ms task owns the server and answers
  commands; the 100 ms task only reads the parameters. No seed/key.

`tools/xcp_blink_sil.py` runs the image in QEMU with CAN0 on a private vcan in an
unprivileged network namespace (`unshare -rn`), so it never shares the host's
`vcan0`. It connects over raw XCP, writes six parameter sets (all on, each one
off, all off, all on again), reads each back, and checks each LED on the SIL in
virtual time: period within 1 ms of nominal while on, no edges and off while off.

```text
make BIN=xcp_blink
python3 tools/xcp_blink_sil.py             # about 20 s of host time
```

Result: PASS. CONNECT answers `ff 05 01 08 00 08 01 01` (big endian, CTO/DTO 8);
periods measured exactly 2000, 1000 and 500 ms; disabled LEDs show no edges.
