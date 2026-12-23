//! Purpose: Bring the system clock from the 16 MHz IRCOSC reset default to PLL0 from the 40 MHz XOSC.
//! Rationale: MC_ME mode configuration is the only supported way to switch SYSCLK; PLLDIG sets the PLL, MC_CGM the bus dividers.
//! Assumptions: DEVKIT-MPC5744P fits a 40 MHz crystal; the part runs from flash in DRUN/RUN0.
//! Constraints: Offsets and field positions are from memory of the MPC5744P RM and must be checked before hardware use.
//! Reference: plans/20261219_222301_devkit-mpc5744p-hal-remaining-blocks.md
use crate::reg::Block;

const MC_ME: Block = Block(0xFFFB_8000);
const ME_GS: usize = 0x00;
const ME_MCTL: usize = 0x04;
const ME_DRUN_MC: usize = 0x2C;
const ME_RUN0_MC: usize = 0x30;
const KEY: u32 = 0x5AF0;

/// Purpose: PLLDIG register block.
/// Rationale: 0xFFFB_0080 is XOSC; the PLL dividers written there left PLL0 unable to lock.
/// Reference: MPC5744P.h (NXP DEVKIT-MPC5744P examples), PLLDIG at 0xFFFB0100
/// Reference: plans/20261223_011413_plldig-base-address.md
const PLLDIG: Block = Block(0xFFFB_0100);
const PLL0CR: usize = 0x00;
const PLL0SR: usize = 0x04;
const PLL0DV: usize = 0x08;

const MC_CGM: Block = Block(0xFFFB_0000);
const CGM_SC_DC0: usize = 0x7E8; // PBRIDGE divider
const CGM_AC0_SC: usize = 0x800; // aux clock 0 source (motor control / ADC / SGEN)
const CGM_AC0_DC0: usize = 0x808;
const CGM_AC0_DC2: usize = 0x810; // SARADC clock divider
const CGM_AC3_SC: usize = 0x860; // PLL0 reference select

/// SYSCLK source codes for the ME mode config register.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum SysClk { Irc = 0, Xosc = 1, Pll0Phi = 2 }

const MC_IRCON: u32 = 1 << 4;
const MC_XOSCON: u32 = 1 << 5;
const MC_PLL0ON: u32 = 1 << 6;
const MC_FLAON_NORMAL: u32 = 3 << 16;
const MC_MVRON: u32 = 1 << 20;

/// PLL0 divider settings. fvco = fref * mfd / prediv; PHI = fvco / rfdphi; PHI1 = fvco / rfdphi1.
#[derive(Clone, Copy)]
pub struct Pll0 { pub prediv: u8, pub mfd: u8, pub rfdphi: u8, pub rfdphi1: u8 }

impl Pll0 {
    /// 40 MHz XOSC -> 800 MHz VCO -> 200 MHz PHI, 80 MHz PHI1.
    pub const MHZ200_FROM_40: Pll0 = Pll0 { prediv: 1, mfd: 20, rfdphi: 4, rfdphi1: 10 };
    /// 40 MHz XOSC -> 640 MHz VCO -> 160 MHz PHI.
    pub const MHZ160_FROM_40: Pll0 = Pll0 { prediv: 1, mfd: 16, rfdphi: 4, rfdphi1: 8 };

    pub const fn phi_hz(self, fref: u32) -> u32 { fref / self.prediv as u32 * self.mfd as u32 / self.rfdphi as u32 }
}

/// Resulting frequencies after `init`.
#[derive(Clone, Copy, Debug)]
pub struct Clocks { pub sys_hz: u32, pub pbridge_hz: u32, pub adc_hz: u32, pub motc_hz: u32 }

fn mode_switch(target: u32) {
    MC_ME.w32(ME_MCTL, target | KEY);
    MC_ME.w32(ME_MCTL, target | (!KEY & 0xFFFF));
    while MC_ME.r32(ME_GS) & (1 << 27) != 0 {} // S_MTRANS
}

fn div_reg(div: u8) -> u32 { (1 << 31) | ((div.saturating_sub(1) as u32 & 0xFF) << 16) }

/// Start XOSC and PLL0, set dividers, and switch DRUN then RUN0 onto PLL0 PHI.
pub fn init(pll: Pll0, xosc_hz: u32) -> Clocks {
    // Bus dividers before the clock gets fast: PBRIDGE = SYS/4, AC0 (MOTC) = SYS/1, SARADC = SYS/4.
    MC_CGM.w32(CGM_SC_DC0, div_reg(4));
    MC_CGM.w32(CGM_AC3_SC, 1 << 24); // PLL0 ref = XOSC
    MC_CGM.w32(CGM_AC0_SC, 2 << 24); // AC0 source = PLL0 PHI
    MC_CGM.w32(CGM_AC0_DC0, div_reg(1));
    MC_CGM.w32(CGM_AC0_DC2, div_reg(4));

    PLLDIG.w32(PLL0CR, 0);
    PLLDIG.w32(
        PLL0DV,
        ((pll.rfdphi1 as u32 & 0xF) << 27) | ((pll.rfdphi as u32 & 0x3F) << 16)
            | ((pll.prediv as u32 & 7) << 12) | (pll.mfd as u32 & 0x7F),
    );

    let mc = MC_MVRON | MC_FLAON_NORMAL | MC_IRCON | MC_XOSCON | MC_PLL0ON | SysClk::Pll0Phi as u32;
    MC_ME.w32(ME_DRUN_MC, mc);
    MC_ME.w32(ME_RUN0_MC, mc);
    mode_switch(0x3 << 28); // DRUN
    while PLLDIG.r32(PLL0SR) & (1 << 2) == 0 {} // LOCK
    mode_switch(0x4 << 28); // RUN0

    let sys = pll.phi_hz(xosc_hz);
    Clocks { sys_hz: sys, pbridge_hz: sys / 4, adc_hz: sys / 4, motc_hz: sys }
}

/// Purpose: Set the SARADC clock divider (MC_CGM AC0_DC2) on auxiliary clock 0 (PLL0 PHI after `init`).
/// Rationale: NXP's examples write AC0_DC2 = 0x80040000, divide by 5; `init` uses 4.
///   Returns the ADC clock for a given system clock so the caller can update its `Clocks`.
/// Reference: NXP DEVKIT-MPC5744P examples, Buttons_Pot_CAN_MPC5744P/src/adc.c adc_init()
/// Reference: plans/20261223_024108_vendor-examples-rust-ports.md
pub fn set_saradc_divider(div: u8, sys_hz: u32) -> u32 {
    MC_CGM.w32(CGM_AC0_SC, 2 << 24); // AC0 source = PLL0 PHI
    MC_CGM.w32(CGM_AC0_DC2, div_reg(div));
    sys_hz / div.max(1) as u32
}

/// Clocks at reset, before `init`.
pub const RESET: Clocks = Clocks { sys_hz: 16_000_000, pbridge_hz: 8_000_000, adc_hz: 8_000_000, motc_hz: 16_000_000 };

/// CLKOUT0 source of MC_CGM auxiliary clock 6 (AC6_SC.SELCTL).
pub mod clkout {
    pub const FIRC: u8 = 0;
    pub const PLL0_PHI: u8 = 2;
}
const AC6_SC: usize = 0x8C0;
const AC6_DC0: usize = 0x8C8;

/// Purpose: CLKOUT0 = source / (div + 1), as NXP's clock_out_FIRC / clock_out_PLL.
/// Rationale: Three read-modify-writes in NXP's order (SELCTL, DE, DIV) so the register writes match.
/// Assumptions: The pad (PB6 on the DEVKIT) is set to the clock output separately.
/// Reference: DEVKIT-MPC5744P-Examples basics/Hello_World/src/gpio.c clock_out_FIRC
/// Reference: MPC5744P.h MC_CGM AC6_SC (0x8C0, SELCTL bits 26:24), AC6_DC0 (0x8C8, DE bit 31, DIV bits 22:16)
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
pub fn clkout0(source: u8, div: u8) {
    MC_CGM.m32(AC6_SC, 0x7 << 24, (source as u32 & 0x7) << 24);
    MC_CGM.m32(AC6_DC0, 1 << 31, 1 << 31);
    MC_CGM.m32(AC6_DC0, 0x7F << 16, (div as u32 & 0x7F) << 16);
}
