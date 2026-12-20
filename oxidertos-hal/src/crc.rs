//! Purpose: Compute CRC-32, CRC-16-CCITT and CRC-8 in hardware.
//! Rationale: The CRC unit has independent contexts, so one module call per context keeps users from sharing state.
//! Assumptions: CRC_0 at 0xFFF6_4000 with 3 contexts of 16 bytes each; POLYG field in CFG bits 3:2.
//! Constraints: Field layout is from memory of the RM; check results against a software CRC before relying on them.
//! Reference: plans/20261219_222301_devkit-mpc5744p-hal-remaining-blocks.md
use crate::reg::Block;

const CRC: Block = Block(0xFFF6_4000);
const CTX: usize = 0x10;
const CFG: usize = 0x0;
const INP: usize = 0x4;
const CSTAT: usize = 0x8;
const OUTP: usize = 0xC;

const CFG_SWAP: u32 = 1 << 4;
const CFG_INV: u32 = 1 << 5;
const CFG_SWAP_BITWISE: u32 = 1 << 7;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Poly { Ccitt = 0, Crc32 = 1, Crc8 = 2 }

#[derive(Clone, Copy)]
pub struct Crc { ctx: u8, poly: Poly }

impl Crc {
    /// Context 0..=2. Settings for the common variants: CRC-32 (IEEE, reflected, inverted), CCITT-FALSE, CRC-8 (poly 0x07).
    pub fn new(ctx: u8, poly: Poly) -> Self {
        let c = Crc { ctx: ctx % 3, poly };
        let cfg = (poly as u32) << 2
            | if poly == Poly::Crc32 { CFG_INV | CFG_SWAP | CFG_SWAP_BITWISE } else { 0 };
        CRC.w32(c.o() + CFG, cfg);
        c.reset();
        c
    }
    fn o(self) -> usize { CTX * self.ctx as usize }

    pub fn reset(self) {
        let seed = match self.poly { Poly::Crc32 => 0xFFFF_FFFF, Poly::Ccitt => 0xFFFF, Poly::Crc8 => 0 };
        CRC.w32(self.o() + CSTAT, seed);
    }

    pub fn feed(self, data: &[u8]) {
        let base = self.o() + INP;
        for &b in data { CRC.w8(base + 3, b) } // byte write to the low lane
    }

    pub fn result(self) -> u32 {
        let v = CRC.r32(self.o() + OUTP);
        match self.poly { Poly::Crc32 => v, Poly::Ccitt => v & 0xFFFF, Poly::Crc8 => v & 0xFF }
    }

    pub fn checksum(self, data: &[u8]) -> u32 { self.reset(); self.feed(data); self.result() }
}
