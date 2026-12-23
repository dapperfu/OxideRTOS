//! SIUL2: pad configuration and GPIO. Pin number = port*16 + bit (PA0 = 0, PB0 = 16, ...).
use crate::reg::Block;

const SIUL2: Block = Block(0xFFFC_0000);
const MSCR: usize = 0x240;
const IMCR: usize = 0xA40;
const GPDO: usize = 0x1300;
const GPDI: usize = 0x1500;

pub const OBE: u32 = 1 << 25;
pub const ODE: u32 = 1 << 24;
pub const SMC: u32 = 1 << 23;
pub const APC: u32 = 1 << 22;
pub const IBE: u32 = 1 << 19;
/// Purpose: Pull select and pull enable of MSCR.
/// Rationale: NXP's header puts PUS above PUE; they were swapped here, harmless only while both are set together.
/// Reference: MPC5744P.h (NXP DEVKIT-MPC5744P examples), SIUL2_MSCR_tag: PUS bit 17, PUE bit 16
/// Reference: plans/20261223_024108_vendor-examples-rust-ports.md
pub const PUS: u32 = 1 << 17;
pub const PUE: u32 = 1 << 16;
pub const SRC_FULL: u32 = 3 << 28;

pub fn mscr(pin: u16, val: u32) { SIUL2.w32(MSCR + 4 * pin as usize, val) }
/// Purpose: Change some MSCR bits of a pad and keep the others, as NXP's `SIUL2.MSCR[p].B.x = v` writes do.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
pub fn mscr_modify(pin: u16, clr: u32, set: u32) { SIUL2.m32(MSCR + 4 * pin as usize, clr, set) }
/// Route an input function (IMCR index from RM table) to a source selector.
pub fn imcr(index: u16, sss: u8) { SIUL2.w32(IMCR + 4 * index as usize, sss as u32 & 0xF) }

pub fn output(pin: u16, alt: u8) { mscr(pin, SRC_FULL | OBE | SMC | (alt as u32 & 0xF)) }
pub fn input(pin: u16, pull_up: bool) {
    mscr(pin, SMC | IBE | if pull_up { PUE | PUS } else { 0 })
}

/// Purpose: Connect a pad to its ADC input (analog pad control), digital buffers off.
/// Rationale: The NXP ADC examples set only MSCR.APC on the potentiometer pad.
/// Reference: MPC5744P.h (NXP DEVKIT-MPC5744P examples), SIUL2_MSCR_tag: APC bit 22
/// Reference: plans/20261223_024108_vendor-examples-rust-ports.md
pub fn analog(pin: u16) { mscr(pin, APC) }

pub fn set(pin: u16, high: bool) { SIUL2.w8(GPDO + pin as usize, high as u8) }
pub fn get(pin: u16) -> bool { SIUL2.r8(GPDI + pin as usize) & 1 != 0 }
/// Purpose: The level the pad is driven to (GPDO), not the level it reads (GPDI).
/// Rationale: An output with its input buffer off reads 0 on GPDI; NXP's LED examples test GPDO.
/// Reference: NXP DEVKIT-MPC5744P examples, Buttons_Pot_CAN_MPC5744P/src/led.c led_red_is_on()
/// Reference: plans/20261223_024108_vendor-examples-rust-ports.md
pub fn driven(pin: u16) -> bool { SIUL2.r8(GPDO + pin as usize) & 1 != 0 }
pub fn toggle(pin: u16) { set(pin, SIUL2.r8(GPDO + pin as usize) & 1 == 0) }

#[derive(Clone, Copy)]
pub struct Pin(pub u16);
impl Pin {
    pub fn into_output(self) -> Self { output(self.0, 0); self }
    pub fn into_input(self, pull_up: bool) -> Self { input(self.0, pull_up); self }
    pub fn set_high(self) { set(self.0, true) }
    pub fn set_low(self) { set(self.0, false) }
    pub fn toggle(self) { toggle(self.0) }
    pub fn is_high(self) -> bool { get(self.0) }
    pub fn is_driven_high(self) -> bool { driven(self.0) }
}
