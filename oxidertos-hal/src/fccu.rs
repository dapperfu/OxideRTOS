//! Purpose: Let software read which non-critical faults the FCCU has latched and clear them.
//! Rationale: Reading and clearing is the minimum needed to diagnose a fault reset; configuring reactions changes safety behavior and is left out.
//! Assumptions: FCCU at 0xFBF5_8000; status is refreshed by operation OP3; NCF_S registers clear after the NCFK key.
//! Constraints: Does not change fault reactions or leave the CONFIG state. Offsets and keys are from memory of the RM.
//! Reference: plans/20261219_222301_devkit-mpc5744p-hal-remaining-blocks.md
use crate::reg::Block;

const FCCU: Block = Block(0xFBF5_8000);
const CTRL: usize = 0x00;
const CTRLK: usize = 0x04;
const NCF_S: usize = 0x80; // NCF_S0..NCF_S3
const NCFK: usize = 0x90;
const STAT: usize = 0xC0;

const KEY_OP3: u32 = 0x913B_7E3C;
const KEY_NCF: u32 = 0xAB34_98FE;
const OP_READ_STATUS: u32 = 3;
const OPS_MASK: u32 = 3 << 6;
const OPS_DONE: u32 = 3 << 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State { Normal, Config, Alarm, Fault, Unknown(u32) }

fn run_op(op: u32, key: u32) {
    FCCU.w32(CTRLK, key);
    FCCU.w32(CTRL, op);
    while FCCU.r32(CTRL) & OPS_MASK != OPS_DONE {}
}

pub fn state() -> State {
    run_op(OP_READ_STATUS, KEY_OP3);
    match FCCU.r32(STAT) & 7 {
        0 => State::Normal, 1 => State::Config, 2 => State::Alarm, 3 => State::Fault,
        v => State::Unknown(v),
    }
}

/// Latched non-critical faults, 128 bits as four words.
pub fn faults() -> [u32; 4] {
    let mut f = [0u32; 4];
    for (i, w) in f.iter_mut().enumerate() { *w = FCCU.r32(NCF_S + 4 * i); }
    f
}

/// Clear the faults set in `mask` (same layout as `faults`).
pub fn clear(mask: [u32; 4]) {
    for (i, &m) in mask.iter().enumerate() {
        if m != 0 {
            FCCU.w32(NCFK, KEY_NCF);
            FCCU.w32(NCF_S + 4 * i, m);
        }
    }
}

pub fn clear_all() { clear(faults()) }
