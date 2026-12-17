//! SAR ADC: 12-bit, 16 channels per unit, software one-shot or scan.
use crate::reg::Block;

#[derive(Clone, Copy)]
pub struct Adc(Block);
pub const ADC_0: Adc = Adc(Block(0xFFE0_0000));
pub const ADC_1: Adc = Adc(Block(0xFFE0_4000));
pub const ADC_2: Adc = Adc(Block(0xFBE0_0000));
pub const ADC_3: Adc = Adc(Block(0xFBE0_4000));

const MCR: usize = 0x00;
const MSR: usize = 0x04;
const ISR: usize = 0x10;
const CEOCFR0: usize = 0x14;
const IMR: usize = 0x20;
const CIMR0: usize = 0x24;
const CTR0: usize = 0x94;
const NCMR0: usize = 0xA4;
const CDR: usize = 0x100;

const MCR_PWDN: u32 = 1 << 0;
const MCR_ADCLKSEL: u32 = 1 << 8;
const MCR_NSTART: u32 = 1 << 24;
const MCR_MODE_SCAN: u32 = 1 << 29;
const MCR_CTUEN: u32 = 1 << 17;
const MCR_OWREN: u32 = 1 << 31;
const CDR_VALID: u32 = 1 << 19;

impl Adc {
    /// Power up. `full_clock` selects bus clock instead of bus/2.
    pub fn init(self, full_clock: bool) {
        let b = self.0;
        b.m32(MCR, 0, MCR_PWDN);
        while (b.r32(MSR) & 7) != 1 {} // ADCSTATUS = power-down
        b.w32(MCR, MCR_PWDN | MCR_OWREN | if full_clock { MCR_ADCLKSEL } else { 0 });
        b.w32(CTR0, 0x15); // sample time; tune for source impedance
        b.m32(MCR, MCR_PWDN, 0);
        while (b.r32(MSR) & 7) != 0 {} // idle
    }

    /// Blocking one-shot conversion; returns 12-bit result.
    pub fn read(self, channel: u8) -> u16 {
        let b = self.0;
        b.w32(NCMR0, 1 << channel);
        b.w32(CEOCFR0, 0xFFFF_FFFF);
        b.w32(ISR, 0x1F);
        b.m32(MCR, MCR_MODE_SCAN, MCR_NSTART);
        loop {
            let d = b.r32(CDR + 4 * channel as usize);
            if d & CDR_VALID != 0 { return (d & 0xFFF) as u16; }
        }
    }

    /// Continuous scan over the channels in `mask`.
    pub fn start_scan(self, mask: u16) {
        self.0.w32(NCMR0, mask as u32);
        self.0.m32(MCR, 0, MCR_MODE_SCAN | MCR_NSTART);
    }
    pub fn stop(self) { self.0.m32(MCR, MCR_NSTART | MCR_MODE_SCAN, 0) }
    pub fn latest(self, channel: u8) -> Option<u16> {
        let d = self.0.r32(CDR + 4 * channel as usize);
        (d & CDR_VALID != 0).then_some((d & 0xFFF) as u16)
    }
    /// Let the CTU trigger conversions.
    pub fn ctu_triggered(self, on: bool) {
        self.0.m32(MCR, MCR_CTUEN, if on { MCR_CTUEN } else { 0 })
    }
    pub fn irq_on_channels(self, mask: u16) {
        self.0.w32(CIMR0, mask as u32);
        self.0.w32(IMR, 1 << 1); // MSKECH
    }
}
