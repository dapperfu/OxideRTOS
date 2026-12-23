# OxideRTOS

[GitHub Pages](https://dapperfu.github.io/OxideRTOS/) · [Requirements (HTML)](https://dapperfu.github.io/OxideRTOS/requirements/)

~~"Cursor, rewrite FreeRTOS in Rust. Make it hard real-time."~~

"Cursor, rewrite FreeRTOS in Rust. Make it hard real-time.", but make it hard real-time.

## What this is (and isn't)

OxideRTOS is an **academic exercise**: a small preemptive kernel written in `no_std`
Rust that exposes the FreeRTOS Kernel V11.3.3 C application interface, developed
with AI coding assistants under a requirements-first, safety-standard-flavoured
process to see how far that process can be pushed.

It is **not** a product and **not** a serious competitor to SafeRTOS, FreeRTOS,
Zephyr or any certified kernel. Nothing here has been certified, independently
reviewed or qualified. The `qualified` Cargo feature names a *configuration*
(kernel only, no host OS, no test hooks), not a certification status. Do not put
this in anything that can hurt someone.

What it is good for:

- Studying how a FreeRTOS-style scheduler, queues and timers fit together in Rust.
- Trying out requirements traceability (StrictDoc `.sdoc` → `@relation` tags → tests).
- Bringing up an RTOS and a register-level HAL on a real PowerPC VLE board.

## Repository layout

| Path | Contents |
|------|----------|
| `src/` | Kernel library `oxide_rtos` (~8 k lines): tasks, scheduler, queues, semaphores/mutexes, event groups, stream/message buffers, software timers, task notifications, static heap |
| `src/port.rs`, `src/port_e200.s` | Host port for tests and the e200z4 (MPC5744P) context switch |
| `include/` | FreeRTOS-compatible C headers (`FreeRTOS.h`, `task.h`, `queue.h`, …) |
| `reqs/` | Requirements in StrictDoc: SSS, SRS, IRS, STP, STD |
| `tests/` | Host tests, one file per requirement (`impl_*` and `verify_*`) |
| `oxidertos-hal/` | Untraced register-level HAL for the MPC5744P |
| `devkit-mpc5744p/` | Demo images for the DEVKIT-MPC5744P |
| `hil/` | Hardware-in-the-loop cases scored from logic-analyzer captures |
| `examples/` | Host start/stop example, DEVKIT example and boot assembly |
| `targets/` | Target JSON specs and linker script |
| `plans/` | Development plans, committed with their TODO checkoffs |
| `docs/` | GitHub Pages site and exported requirements HTML |

## The kernel

- FreeRTOS V11.3.3 API names and C ABI (`xTaskCreateStatic`, `xQueueSend`,
  `xTaskDelayUntil`, `xTimerStart`, …), so FreeRTOS-style application code ports
  with little change.
- Fixed-priority preemptive scheduling with a periodic tick (`configTICK_RATE_HZ`,
  1000 Hz by default, see `src/config.rs`).
- Static allocation throughout; the idle and timer task memory is supplied by the
  application through the usual `vApplicationGet*TaskMemory` hooks.
- Built with `#![no_std]`, `#![deny(warnings)]` and `#![deny(clippy::all)]`.

```bash
make test        # host tests
make lint        # clippy -D warnings
make qualified   # kernel-only build, no default features
make pages       # export requirements HTML into docs/ (needs strictdoc)
```

## The HAL: `oxidertos-hal`

A thin, register-level HAL for the NXP MPC5744P: `siul2` (GPIO/pin mux), `mc_me`,
`clock` (40 MHz XOSC → 200 MHz PLL), `rgm`, `intc`, `stm`, `swt`, `edma`, `crc`,
`fccu`, `pit`, `flexpwm`, `etimer`, `ctu`, `adc`, `dspi`, `linflexd` (UART),
`flexcan`, plus `board` with the DEVKIT pin map and a one-call `board::init()`.

It is a **prototype**: no requirements, no traces, no verification. Base addresses,
bit fields and pin numbers were written from memory of the reference manual and
schematic and need checking against the MPC5744P RM (Rev 6) before trusting them.
FlexRay, ENET, SENT, flash programming and the memory-protection blocks are not
implemented. Details: [`oxidertos-hal/README.md`](oxidertos-hal/README.md).

## The board: NXP DEVKIT-MPC5744P

The only hardware target.

| | |
|---|---|
| MCU | MPC5744P, Power Architecture e200z4 (VLE), lockstep, up to 200 MHz |
| Memory | 2.5 MB flash, 384 KB SRAM |
| Clock | 40 MHz crystal |
| On board | RGB LED (PC11/PC12/PC13, active low), potentiometer, CAN and LIN transceivers, OpenSDA debug/flash over USB |

rustc has no VLE backend, so images are built as
**rustc → LLVM bitcode (fat LTO) → e200 `llc` with `+vle` → `lld` → Intel HEX**,
using the e200 toolchain in `/opt/e200-toolchain` and nightly Rust with `rust-src`.

Demos in `devkit-mpc5744p/`:

| Binary | What it does |
|--------|--------------|
| `devkit-mpc5744p` (default) | Red 1 Hz, blue 2 Hz, green dimmed from the potentiometer via the ADC |
| `rgb_blink` | Red 1 Hz, green 2 Hz, blue 4 Hz, three tasks on `xTaskDelayUntil` |

`rgb_blink` rates, from the 1000 Hz kernel tick (one toggle per half period):

| LED | Pin | Blink rate | Period | Toggle every |
|-----|-----|-----------|--------|--------------|
| Red | PC11 | 1 Hz | 1000 ms | 500 ticks |
| Green | PC12 | 2 Hz | 500 ms | 250 ticks |
| Blue | PC13 | 4 Hz | 250 ms | 125 ticks |

```bash
cd devkit-mpc5744p
make BIN=rgb_blink         # -> target/target/release/image/rgb_blink.{elf,hex}
make BIN=rgb_blink flash
```

## Process

The development rules live in `.rules/claude/` and are deliberately heavy for the
size of the project: plans before builds, one commit per edit, requirements
committed before the code that implements them, and commit messages that record the
prompt and model. That process is the point of the exercise as much as the kernel.

## License

MIT. See [`LICENSE`](LICENSE). FreeRTOS is a trademark of Amazon Web Services;
SafeRTOS is a trademark of WITTENSTEIN high integrity systems. This project is not
affiliated with either.
