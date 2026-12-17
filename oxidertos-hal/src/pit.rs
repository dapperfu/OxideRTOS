//! PIT: periodic interrupt timer, 4 channels clocked from PBRIDGEx_CLK.
use crate::reg::Block;

const PIT: Block = Block(0xFFF8_4000);
const MCR: usize = 0x0;
fn ch(n: u8) -> usize { 0x100 + 0x10 * n as usize }
const LDVAL: usize = 0x0;
const CVAL: usize = 0x4;
const TCTRL: usize = 0x8;
const TFLG: usize = 0xC;

pub fn enable(freeze_in_debug: bool) { PIT.w32(MCR, freeze_in_debug as u32) }

pub fn start(channel: u8, ticks: u32, irq: bool) {
    let c = ch(channel);
    PIT.w32(c + TCTRL, 0);
    PIT.w32(c + LDVAL, ticks.saturating_sub(1));
    PIT.w32(c + TFLG, 1);
    PIT.w32(c + TCTRL, 1 | ((irq as u32) << 1));
}
pub fn stop(channel: u8) { PIT.w32(ch(channel) + TCTRL, 0) }
pub fn current(channel: u8) -> u32 { PIT.r32(ch(channel) + CVAL) }
pub fn expired(channel: u8) -> bool { PIT.r32(ch(channel) + TFLG) & 1 != 0 }
pub fn clear(channel: u8) { PIT.w32(ch(channel) + TFLG, 1) }
