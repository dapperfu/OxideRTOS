# DEVKIT-MPC5744P HAL: remaining blocks

Untraced prototype work in `oxidertos-hal/`. Not part of the `reqs/` baseline or the qualified build.

## Goal

Fill the gaps that keep `oxidertos-hal` from running a board by itself. The demo in
`devkit-mpc5744p/` still pokes INTC and STM registers directly, and nothing brings the
clock tree past the 16 MHz IRCOSC reset default.

## TODOs

- [x] Save this plan to `plans/`
- [x] `clock`: MC_ME mode config, PLLDIG PLL0 to 200 MHz from the 40 MHz XOSC, MC_CGM dividers
- [x] `rgm`: read and clear reset causes (MC_RGM)
- [x] `intc`: software vector mode, priorities, handler table, core external-interrupt enable
- [x] `stm`: system timer module, free-running counter and 4 compare channels
- [x] `swt`: software watchdog, unlock, disable, configure, service
- [x] `edma`: eDMA channel TCD setup and DMAMUX routing
- [x] `crc`: CRC unit, CRC-32 / CCITT / CRC-8 contexts
- [x] `fccu`: fault collection, read and clear non-critical faults
- [x] `board::init` bringing clocks, watchdog and peripheral gates up in one call
- [x] README module table updated
- [x] Move the `devkit-mpc5744p` demo onto `board::init`, `intc` and `stm` (question 11, answered: yes)

## Out of scope in this pass (stated, not hidden)

- **FlexRay, ENET, SENT, SGEN:** I do not know these register maps well enough to write
  them from memory, and I don't believe the DEVKIT routes them to a transceiver or PHY.
  They need the reference manual open.
- **C55FMC flash programming:** wrong sequences here can corrupt the boot image. Needs the RM.
- **SMPU / XBAR / MEMU / STCU2 / PASS / SSCM:** safety and boot infrastructure, not needed to
  run peripherals.

## Questions (asked per `plans-questions.md`; the defaults below are what this pass assumes)

1. Target system clock: 200 MHz PLL0 PHI (default) or a lower, more conservative 160 MHz?
2. Should `board::init` disable the SWT watchdog (default) or leave it running and service it from a task?
3. INTC: software vector mode with a Rust handler table (default), or hardware vector mode with a linker-placed table?
4. Interrupt priorities: is a single preemption level per handler enough, or do you need nesting control in the HAL?
5. Should the HAL own the interrupt handler table, or should OxideRTOS's port own it and the HAL only set priorities?
6. eDMA: polled completion only (default), or wire DMA-done interrupts through `intc`?
7. FCCU: report faults only (default), or configure reactions (reset, alarm) for specific faults?
8. Is FlexRay or ENET actually used on your board setup? If yes, which pins and PHY/transceiver?
9. Do you want flash (C55FMC) erase/program in the HAL, given the brick risk without the RM in hand?
10. Should every register address be checked against a specific RM revision before hardware bring-up, and which revision do you have?
11. Should the demo be moved off its private INTC/STM code onto these modules in this pass, or later?
12. Lockstep/safety: should `board::init` touch FCCU or leave it in reset state (default: leave it)?
