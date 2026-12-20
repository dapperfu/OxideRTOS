# oxidertos-hal — UNTRACED PROTOTYPE

**Not part of the OxideRTOS requirements baseline.** This crate was written without
parent requirements in `reqs/`, carries no `@relation` traces, and has had no
verification. It is excluded from the `oxide_rtos` package and the qualified build
(it declares its own `[workspace]`). Do not link it into any safety-related image
until it is re-developed against approved requirements.

Target: NXP DEVKIT-MPC5744P (e200z4, 200 MHz max).

| Module      | Peripheral                         |
|-------------|------------------------------------|
| `siul2`     | Pin mux / GPIO                     |
| `mc_me`     | Mode entry, peripheral clock gating|
| `clock`     | XOSC + PLL0 to 200 MHz, bus dividers |
| `rgm`       | Reset cause read / clear           |
| `intc`      | Interrupt controller, handler table, `dispatch` |
| `stm`       | System timer, 4 compare channels   |
| `swt`       | Software watchdog                  |
| `edma`      | eDMA + DMAMUX, memcpy helper       |
| `crc`       | Hardware CRC-32 / CCITT / CRC-8    |
| `fccu`      | Fault state, read / clear NCFs     |
| `pit`       | Periodic interrupt timer           |
| `flexpwm`   | FlexPWM_0 / FlexPWM_1              |
| `etimer`    | eTimer_0..2                        |
| `ctu`       | Cross-triggering unit 0/1          |
| `adc`       | SAR ADC_0..3                       |
| `dspi`      | DSPI_0..3                          |
| `linflexd`  | LINFlexD_0/1 in UART mode          |
| `flexcan`   | FlexCAN_0..2                       |
| `board`     | DEVKIT pins (LEDs, CAN, UART) and `init()` bring-up |

Base addresses, bit fields and DEVKIT pin numbers were written from memory of the
MPC5744P reference manual (Rev 6) and board schematic. **Check every one against
the RM before running on hardware.**

Not implemented: FlexRay, ENET, SENT, SGEN, C55FMC flash programming, SMPU/XBAR/MEMU/STCU2.
See `plans/20261219_222301_devkit-mpc5744p-hal-remaining-blocks.md` for why.
