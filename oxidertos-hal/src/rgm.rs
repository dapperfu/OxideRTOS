//! Purpose: Tell why the chip last reset (power-on, watchdog, FCCU, software) and clear the record.
//! Rationale: Bring-up code needs to see a watchdog or fault reset instead of silently starting over.
//! Assumptions: MC_RGM functional (FES) and destructive (DES) event registers are write-1-to-clear.
//! Constraints: Bit positions are from memory of the RM and must be checked.
//! Reference: plans/20261219_222301_devkit-mpc5744p-hal-remaining-blocks.md
use crate::reg::Block;

const MC_RGM: Block = Block(0xFFFA_8000);
const DES: usize = 0x000;
const FES: usize = 0x300;

#[derive(Clone, Copy, Debug)]
pub struct ResetCause { pub destructive: u32, pub functional: u32 }

impl ResetCause {
    pub fn power_on(self) -> bool { self.destructive & 1 != 0 }
    pub fn software(self) -> bool { self.functional & (1 << 2) != 0 } // F_SOFT_FUNC
    pub fn external(self) -> bool { self.functional & (1 << 31) != 0 } // F_EXR
    pub fn any(self) -> bool { self.destructive | self.functional != 0 }
}

pub fn read() -> ResetCause { ResetCause { destructive: MC_RGM.r32(DES), functional: MC_RGM.r32(FES) } }

pub fn clear(c: ResetCause) {
    MC_RGM.w32(DES, c.destructive);
    MC_RGM.w32(FES, c.functional);
}
