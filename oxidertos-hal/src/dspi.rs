//! DSPI in master mode, polled.
use crate::reg::Block;

#[derive(Clone, Copy)]
pub struct Dspi(Block);
pub const DSPI_0: Dspi = Dspi(Block(0xFFE7_0000));
pub const DSPI_1: Dspi = Dspi(Block(0xFFE7_4000));
pub const DSPI_2: Dspi = Dspi(Block(0xFBE7_0000));
pub const DSPI_3: Dspi = Dspi(Block(0xFBE7_4000));

const MCR: usize = 0x00;
const CTAR0: usize = 0x0C;
const SR: usize = 0x2C;
const RSER: usize = 0x30;
const PUSHR: usize = 0x34;
const POPR: usize = 0x38;

const MCR_MSTR: u32 = 1 << 31;
const MCR_HALT: u32 = 1 << 0;
const MCR_CLR_TXF: u32 = 1 << 11;
const MCR_CLR_RXF: u32 = 1 << 10;
const MCR_PCSIS_ALL: u32 = 0xFF << 16;
const SR_TCF: u32 = 1 << 31;
const SR_RFDF: u32 = 1 << 17;

#[derive(Clone, Copy)]
pub struct Config {
    pub frame_bits: u8, // 4..=16
    pub cpol: bool,
    pub cpha: bool,
    pub lsb_first: bool,
    /// CTAR PBR (0..3 => /2,/3,/5,/7) and BR (0..15) fields.
    pub pbr: u8,
    pub br: u8,
}

impl Dspi {
    pub fn init(self, cfg: Config) {
        let b = self.0;
        b.w32(MCR, MCR_MSTR | MCR_PCSIS_ALL | MCR_HALT | MCR_CLR_TXF | MCR_CLR_RXF);
        let ctar = ((cfg.frame_bits.clamp(4, 16) as u32 - 1) << 27)
            | ((cfg.cpol as u32) << 26)
            | ((cfg.cpha as u32) << 25)
            | ((cfg.lsb_first as u32) << 24)
            | ((cfg.pbr as u32 & 3) << 16)
            | (0x1 << 12) | (0x1 << 8) | (0x1 << 4) // CSSCK/ASC/DT modest delays
            | (cfg.br as u32 & 0xF);
        b.w32(CTAR0, ctar);
        b.w32(RSER, 0);
        b.w32(SR, 0xFFFF_FFFF);
        b.m32(MCR, MCR_HALT, 0);
    }

    /// Full-duplex single frame on chip select `cs`; `cont` keeps CS asserted.
    pub fn transfer(self, cs: u8, word: u16, cont: bool) -> u16 {
        let b = self.0;
        b.w32(SR, SR_TCF | SR_RFDF);
        b.w32(PUSHR, ((cont as u32) << 31) | (1 << (16 + (cs as u32 & 7))) | word as u32);
        while b.r32(SR) & SR_RFDF == 0 {}
        let r = b.r32(POPR) as u16;
        b.w32(SR, SR_TCF | SR_RFDF);
        r
    }

    pub fn transfer_in_place(self, cs: u8, buf: &mut [u8]) {
        let n = buf.len();
        for (i, x) in buf.iter_mut().enumerate() {
            *x = self.transfer(cs, *x as u16, i + 1 < n) as u8;
        }
    }
}
