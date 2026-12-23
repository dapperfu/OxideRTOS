# XCP LED blink example

## Goal

A third DEVKIT-MPC5744P example, `xcp_blink`, that links the Rust XCP
server (`/projects/xcp-tools-rs/server-reference/rust/xcp-server`, the crate
`server-rust/` demos) into OxideRTOS. A 100 ms task blinks the D7 LEDs;
three XCP calibration parameters `red`, `blue`, `green` turn each LED's
blinking on (1) or off (0). Rates: red 0.5 Hz, blue 1 Hz, green 2 Hz.

## Design

- `devkit-mpc5744p/Cargo.toml`: `xcp-server` as a path dependency,
  `default-features = false, features = ["macros"]` (no_std, core only).
- `devkit-mpc5744p/src/bin/xcp_blink.rs`:
  - `#[calibration] static red/blue/green: u8 = 1`.
  - `#[measurement(event = EV_100MS)] static red_led/blue_led/green_led: u8`
    (1 = lit) for DAQ.
  - LED task, priority 1, `xTaskDelayUntil` every 100 ms. Blink periods in
    100 ms steps: red 0.5 Hz = 20 steps (on 10, off 10), blue 1 Hz = 10 steps
    (on 5, off 5), green 2 Hz = 5 steps (on 2, off 3: a 100 ms task cannot make
    250 ms halves). A parameter at 0 turns the LED off and holds it off.
  - XCP task, priority 2, every 1 ms: drain the CAN RX mailbox into
    `Server::command`; when the LED task flags a finished step, call
    `Server::event` for the 100 ms event. Only this task touches the server.
  - XCP on CAN0: commands on 0x7E0, responses and DAQ on 0x7E1 (as the C
    example LED_Blink_XCP_MPC5744P), 500 kbit/s, one packet per frame, CTO/DTO 8.
  - DAQ timestamp from the STM count, in microseconds.
- Linker: keep the `xcp_symbols` records (`-z nostart-stop-gc`) so
  `xcp-a2l` can read them; A2L generation itself is not in scope if DWARF
  does not survive the bitcode -> VLE pipeline.
- `devkit-mpc5744p/tools/xcp_blink_sil.py`: QEMU with FlexCAN_0 bridged to
  a private vcan in an unprivileged network namespace (`unshare -rn`), so the
  test never shares the host's `vcan0` with other runs, and the SIL harness; raw XCP over SocketCAN: CONNECT, write each
  parameter (SET_MTA + DOWNLOAD, addresses from `nm`), check the LED edges
  on the SIL in virtual time (rate while on, no edges while off).

## Questions (answered with defaults)

1. Which rate for which LED? Default: in the order given, red 0.5 Hz, blue 1 Hz, green 2 Hz.
2. Frequency or toggle rate? Default: full blink period (on + off); green is 200/300 ms on/off to keep exactly 2 Hz on a 100 ms task.
3. Parameter type and values? Default: `u8`, 0 = off, anything else = blink.
4. Default at boot? Default: all three blinking (1).
5. LED state when disabled? Default: off.
6. Phase when re-enabled? Default: the blink restarts lit at the next 100 ms step.
7. XCP CAN IDs? Default: 0x7E0 command, 0x7E1 response (as the C example).
8. Bit rate? Default: 500 kbit/s, as the main demo.
9. Command handling in the 100 ms task too? Default: no; a 1 ms XCP task, so a master's command timeout (often 25 ms) holds. The LED logic stays in the 100 ms task.
10. Expose LED states as measurements? Default: yes, `red_led`, `blue_led`, `green_led` on event `100ms`.
11. Security (seed/key)? Default: none (`Unrestricted`), demo only.
12. A2L file? Default: try `xcp-a2l`; if the ELF lacks DWARF, write the parameters' addresses from `nm` and note it.
13. Keep the 0x111 / 0x4B3 frames? Default: not in this example; the main demo has them.

## TODO

- [x] Save this plan to `plans/`
- [x] xcp-server dependency builds for the e200 target
- [x] xcp_blink example
- [x] SIL test over SocketCAN
- [x] README section with results
