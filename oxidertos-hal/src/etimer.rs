//! eTimer: 6 x 16-bit channels per module.
use crate::reg::Block;

#[derive(Clone, Copy)]
pub struct ETimer(Block);
pub const ETIMER_0: ETimer = ETimer(Block(0xFFE1_8000));
pub const ETIMER_1: ETimer = ETimer(Block(0xFFE1_C000));
pub const ETIMER_2: ETimer = ETimer(Block(0xFFE2_0000));

const CH: usize = 0x20;
const COMP1: usize = 0x00;
const COMP2: usize = 0x02;
const CAPT1: usize = 0x04;
const LOAD: usize = 0x08;
const CNTR: usize = 0x0C;
const CTRL1: usize = 0x0E;
const CTRL2: usize = 0x10;
const CTRL3: usize = 0x12;
const STS: usize = 0x14;
const INTDMA: usize = 0x16;
const CMPLD1: usize = 0x18;
const CMPLD2: usize = 0x1A;
const CCCTRL: usize = 0x1C;
const ENBL: usize = 0x10C;

/// Primary count source: 0x18 + n = IP bus clock / 2^n.
pub fn ipbus_div(pow2: u8) -> u8 { 0x18 + (pow2 & 7) }

impl ETimer {
    fn o(n: u8) -> usize { CH * n as usize }

    /// Free-running up-counter that reloads LOAD on COMP1 match (period timer).
    pub fn periodic(self, ch: u8, pcs: u8, period: u16) {
        let b = self.0;
        let o = Self::o(ch);
        b.m16(ENBL, 1 << ch, 0);
        b.w16(o + LOAD, 0);
        b.w16(o + CNTR, 0);
        b.w16(o + COMP1, period.saturating_sub(1));
        b.w16(o + CTRL1, (1 << 13) | ((pcs as u16 & 0x1F) << 8) | (1 << 5)); // count rising, LENGTH
        b.w16(o + CTRL2, 0);
        b.w16(o + CTRL3, 0);
        b.w16(o + STS, 0xFFFF);
        b.m16(ENBL, 0, 1 << ch);
    }

    /// Input capture on rising edges of the channel's input pin into CAPT1.
    pub fn capture(self, ch: u8, pcs: u8) {
        let b = self.0;
        let o = Self::o(ch);
        b.m16(ENBL, 1 << ch, 0);
        b.w16(o + CTRL1, (1 << 13) | ((pcs as u16 & 0x1F) << 8) | (ch as u16 & 7));
        b.w16(o + CCCTRL, (1 << 6) | 1); // CPT1MODE rising, ARM
        b.w16(o + STS, 0xFFFF);
        b.m16(ENBL, 0, 1 << ch);
    }

    pub fn count(self, ch: u8) -> u16 { self.0.r16(Self::o(ch) + CNTR) }
    pub fn captured(self, ch: u8) -> u16 { self.0.r16(Self::o(ch) + CAPT1) }
    pub fn status(self, ch: u8) -> u16 { self.0.r16(Self::o(ch) + STS) }
    pub fn clear_status(self, ch: u8, bits: u16) { self.0.w16(Self::o(ch) + STS, bits) }
    pub fn compare2(self, ch: u8, v: u16) { self.0.w16(Self::o(ch) + COMP2, v) }
    pub fn irq_enable(self, ch: u8, bits: u16) { self.0.w16(Self::o(ch) + INTDMA, bits) }
    pub fn stop(self, ch: u8) { self.0.m16(ENBL, 1 << ch, 0) }

    /// Purpose: Variable-frequency PWM on one channel with the caller's control words, in NXP's order.
    /// Rationale: NXP's HeartBeatCAN etimer_pwm_init writes CTRL1 = 0, LOAD, COMP1/CMPLD1 = period,
    ///   COMP2/CMPLD2 = 0, CCCTRL, INTDMA = 0, CTRL2, CTRL3, then CTRL1 last and ENBL = this channel only;
    ///   taking the words keeps the port's register writes identical to the C build.
    /// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
    pub fn pwm_raw(self, ch: u8, period: u16, ctrl1: u16, ctrl2: u16, ctrl3: u16, ccctrl: u16) {
        let b = self.0;
        let o = Self::o(ch);
        b.w16(o + CTRL1, 0);
        b.w16(o + LOAD, 0);
        b.w16(o + COMP1, period);
        b.w16(o + CMPLD1, period);
        b.w16(o + COMP2, 0);
        b.w16(o + CMPLD2, 0);
        b.w16(o + CCCTRL, ccctrl);
        b.w16(o + INTDMA, 0);
        b.w16(o + CTRL2, ctrl2);
        b.w16(o + CTRL3, ctrl3);
        b.w16(o + CTRL1, ctrl1);
        b.w16(ENBL, 1 << ch);
    }

    /// Next COMP2 value, loaded by the channel at its next compare (CMPLD2).
    pub fn set_compare2_load(self, ch: u8, v: u16) { self.0.w16(Self::o(ch) + CMPLD2, v) }
}
