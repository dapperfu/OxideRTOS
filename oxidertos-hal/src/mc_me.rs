//! MC_ME: mode entry and peripheral clock gating.
use crate::reg::Block;

const MC_ME: Block = Block(0xFFFB_8000);
const GS: usize = 0x00;
const MCTL: usize = 0x04;
const RUN_PC0: usize = 0x80;
const PCTL: usize = 0xC0;
const KEY: u32 = 0x5AF0;

/// Make RUN_PC0 enable peripherals in every mode.
pub fn enable_run_pc0_all() { MC_ME.w32(RUN_PC0, 0xFE) }

/// Point a peripheral's PCTL at RUN_PC0. `pctl` is the PCTL index from the RM table.
pub fn gate_on(pctl: u16) { MC_ME.w8(PCTL + pctl as usize, 0) }

/// Purpose: Set run peripheral configuration `n` (0..=7): bit k on = clocked in mode k.
/// Rationale: NXP's examples gate all off with RUN_PC[0] = 0 and put the peripherals they use on
///   RUN_PC[1] = 0xFE; `enable_run_pc0_all` would instead clock every peripheral left at PCTL reset.
/// Reference: NXP DEVKIT-MPC5744P examples, Buttons_Pot_CAN_MPC5744P/src/main.c peri_clock_gating()
/// Reference: plans/20261223_024108_vendor-examples-rust-ports.md
pub fn set_run_pc(n: u8, modes: u32) { MC_ME.w32(RUN_PC0 + 4 * (n as usize & 7), modes) }

/// Point a peripheral's PCTL at run configuration `run_cfg` (RUN_PC[run_cfg]).
pub fn gate(pctl: u16, run_cfg: u8) { MC_ME.w8(PCTL + pctl as usize, run_cfg & 7) }

/// Re-enter the current mode so new PCTL settings take effect.
pub fn apply() {
    let mode = MC_ME.r32(GS) & 0xF000_0000;
    MC_ME.w32(MCTL, mode | KEY);
    MC_ME.w32(MCTL, mode | (!KEY & 0xFFFF));
    while MC_ME.r32(GS) & (1 << 27) != 0 {} // S_MTRANS
}

/// PCTL indices (RM "Peripheral control registers" table).
/// Purpose: MC_ME PCTL index of each peripheral this HAL gates.
/// Rationale: Several numbers were wrong (ADC_1 was 238, but 238 is not ADC_1 and 239 is SGEN_0);
///   every entry is now taken from NXP's header.
/// Reference: MPC5744P.h (NXP DEVKIT-MPC5744P examples), struct MC_ME_tag PCTLn comments
/// Reference: plans/20261223_024108_vendor-examples-rust-ports.md
pub mod pctl {
    pub const DSPI_0: u16 = 99; pub const DSPI_1: u16 = 98;
    pub const DSPI_2: u16 = 209; pub const DSPI_3: u16 = 208;
    pub const FLEXCAN_0: u16 = 79; pub const FLEXCAN_1: u16 = 78; pub const FLEXCAN_2: u16 = 77;
    pub const LINFLEX_0: u16 = 204; pub const LINFLEX_1: u16 = 91;
    pub const FLEXPWM_0: u16 = 255; pub const FLEXPWM_1: u16 = 144;
    pub const ETIMER_0: u16 = 247; pub const ETIMER_1: u16 = 137; pub const ETIMER_2: u16 = 245;
    pub const CTU_0: u16 = 251; pub const CTU_1: u16 = 141;
    pub const ADC_0: u16 = 237; pub const ADC_1: u16 = 126;
    pub const ADC_2: u16 = 235; pub const ADC_3: u16 = 124;
    pub const PIT_0: u16 = 30;
}
