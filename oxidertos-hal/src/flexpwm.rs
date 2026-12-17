//! FlexPWM: 4 submodules, each with complementary A/B outputs.
use crate::reg::Block;

#[derive(Clone, Copy)]
pub struct FlexPwm(Block);
pub const FLEXPWM_0: FlexPwm = FlexPwm(Block(0xFFE2_4000));
pub const FLEXPWM_1: FlexPwm = FlexPwm(Block(0xFFE2_8000));

const SM: usize = 0x60;
const INIT: usize = 0x02;
const CTRL2: usize = 0x04;
const CTRL1: usize = 0x06;
const VAL: usize = 0x08; // VAL0..VAL5, 2 bytes each
const OCTRL: usize = 0x18;
const STS: usize = 0x1A;
const INTEN: usize = 0x1C;
const DTCNT0: usize = 0x24;
const DTCNT1: usize = 0x26;
const OUTEN: usize = 0x140;
const MASK: usize = 0x142;
const MCTRL: usize = 0x146;

pub const CTRL1_FULL: u16 = 1 << 2;
pub const CTRL2_INDEP: u16 = 1 << 13;
pub const CTRL2_FRCEN: u16 = 1 << 7;
pub const CTRL2_FORCE: u16 = 1 << 6;

#[derive(Clone, Copy)]
pub struct Config {
    /// Prescaler, 0..=7 (divide by 2^n).
    pub prescale: u8,
    /// Counts per PWM period.
    pub period: u16,
    /// Run A/B independently instead of complementary.
    pub independent: bool,
    /// Dead time in counts, complementary mode only.
    pub dead_time: u16,
}

impl FlexPwm {
    fn sm(self, n: u8) -> usize { SM * n as usize }

    /// Set up a submodule as signed center-aligned PWM: counter runs -period/2..period/2.
    pub fn configure(self, sub: u8, cfg: Config) {
        let b = self.0;
        let o = self.sm(sub);
        let half = (cfg.period / 2) as i16;
        b.w16(o + INIT, (-half) as u16);
        b.w16(o + VAL, 0);                         // VAL0: half cycle reload
        b.w16(o + VAL + 2, (half - 1) as u16);     // VAL1: modulo
        b.w16(o + CTRL1, CTRL1_FULL | ((cfg.prescale as u16 & 7) << 4));
        b.w16(o + CTRL2, if cfg.independent { CTRL2_INDEP } else { 0 } | CTRL2_FRCEN);
        b.w16(o + DTCNT0, cfg.dead_time & 0x7FF);
        b.w16(o + DTCNT1, cfg.dead_time & 0x7FF);
        b.w16(o + OCTRL, 0);
        b.w16(o + STS, 0xFFFF);
        b.w16(o + INTEN, 0);
        self.set_duty(sub, cfg.period, 0, 0);
    }

    /// Duty cycles in counts (0..=period) for outputs A and B.
    pub fn set_duty(self, sub: u8, period: u16, duty_a: u16, duty_b: u16) {
        let b = self.0;
        let o = self.sm(sub);
        let edge = |d: u16| (d.min(period) / 2) as i16;
        let (a, bb) = (edge(duty_a), edge(duty_b));
        b.w16(o + VAL + 4, (-a) as u16);  // VAL2 A on
        b.w16(o + VAL + 6, a as u16);     // VAL3 A off
        b.w16(o + VAL + 8, (-bb) as u16); // VAL4 B on
        b.w16(o + VAL + 10, bb as u16);   // VAL5 B off
        self.load(1 << sub);
    }

    /// Latch buffered VALx registers for the submodules in `mask`.
    pub fn load(self, mask: u8) { self.0.m16(MCTRL, 0, mask as u16 & 0xF) }

    /// Enable A and/or B outputs for submodules in `mask`.
    pub fn enable_outputs(self, mask: u8, a: bool, b: bool) {
        let m = mask as u16 & 0xF;
        let set = if a { m << 8 } else { 0 } | if b { m << 4 } else { 0 };
        self.0.m16(OUTEN, 0, set);
        self.0.m16(MASK, set, 0);
    }

    pub fn disable_outputs(self, mask: u8) {
        let m = mask as u16 & 0xF;
        self.0.m16(OUTEN, (m << 8) | (m << 4), 0);
    }

    /// Start (RUN) the submodules in `mask`.
    pub fn run(self, mask: u8) { self.0.m16(MCTRL, 0, (mask as u16 & 0xF) << 8) }
    pub fn halt(self, mask: u8) { self.0.m16(MCTRL, (mask as u16 & 0xF) << 8, 0) }
}
