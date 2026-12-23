//! CTU: cross-triggering unit linking FlexPWM/eTimer events to ADC conversions.
//! Offsets are lowest-confidence in this crate; check the RM.
use crate::reg::Block;

#[derive(Clone, Copy)]
pub struct Ctu(Block);
pub const CTU_0: Ctu = Ctu(Block(0xFBC1_0000));
pub const CTU_1: Ctu = Ctu(Block(0xFFC1_4000));

const TGSISR: usize = 0x00;
const TGSCR: usize = 0x04;
const TCR: usize = 0x06; // T0CR..T7CR
const TGSCCR: usize = 0x16;
const TGSCRR: usize = 0x18;
const CLCR1: usize = 0x1C;
const THCR1: usize = 0x64;
const CLR: usize = 0x6C; // command list, 24 x u16
const CTUIR: usize = 0xC4;
const CR: usize = 0xC8;

pub const CR_GRE: u16 = 1 << 1; // general reload enable
pub const CR_MRS_SG: u16 = 1 << 0;

impl Ctu {
    /// Route trigger sources (TGSISR bit mask, e.g. PWM reload rising edge) to the TGS.
    pub fn set_inputs(self, mask: u32) { self.0.w32(TGSISR, mask) }
    pub fn set_prescaler(self, prs: u8) { self.0.m16(TGSCR, 3 << 6, (prs as u16 & 3) << 6) }
    pub fn set_compare(self, n: u8, v: u16) { self.0.w16(TCR + 2 * n as usize, v) }
    pub fn set_counter(self, start: u16, reload: u16) {
        self.0.w16(TGSCCR, start);
        self.0.w16(TGSCRR, reload);
    }
    /// Trigger n fires ADC command list starting at `cmd_index`.
    pub fn trigger_to_adc(self, n: u8, cmd_index: u8) {
        let reg = CLCR1 + if n >= 4 { 4 } else { 0 };
        let sh = 8 * (n as u32 % 4);
        self.0.w32(reg, (self.0.r32(reg) & !(0x1F << sh)) | ((cmd_index as u32 & 0x1F) << sh));
        let th = THCR1 + if n >= 4 { 4 } else { 0 };
        self.0.w32(th, self.0.r32(th) | (0x40 << sh)); // TxE: ADC command output enable
    }
    /// Single-conversion command: `adc_unit` 0/1, `channel` 0..15, last in list sets `last`.
    pub fn set_command(self, idx: u8, adc_unit: u8, channel: u8, last: bool, fifo: u8) {
        let v = ((last as u16) << 15) | ((fifo as u16 & 3) << 10) | ((adc_unit as u16 & 1) << 5) | (channel as u16 & 0xF);
        self.0.w16(CLR + 2 * idx as usize, v);
    }
    pub fn irq_enable(self, bits: u16) { self.0.w16(CTUIR, bits) }
    /// Latch double-buffered registers.
    pub fn reload(self) { self.0.m16(CR, 0, CR_GRE | CR_MRS_SG) }
}
