//! Purpose: Expose the 32-bit system timer for timestamps and periodic compare interrupts.
//! Rationale: STM runs from the core clock with no reload, so compare channels give drift-free periodic ticks.
//! Assumptions: STM_0 at 0xFC06_8000, matching the offsets the devkit demo already uses.
//! Constraints: The counter wraps at 2^32; callers compare with wrapping arithmetic.
//! Reference: plans/20261219_222301_devkit-mpc5744p-hal-remaining-blocks.md
use crate::reg::Block;

const STM: Block = Block(0xFC06_8000);
const CR: usize = 0x00;
const CNT: usize = 0x04;
fn ch(n: u8) -> usize { 0x10 + 0x10 * (n as usize & 3) }
const CCR: usize = 0x0;
const CIR: usize = 0x4;
const CMP: usize = 0x8;

/// Start the counter. Count rate = SYSCLK / (prescale + 1).
pub fn start(prescale: u8, freeze_in_debug: bool) {
    STM.w32(CR, ((prescale as u32) << 8) | ((freeze_in_debug as u32) << 1) | 1);
}
pub fn stop() { STM.m32(CR, 1, 0) }
pub fn now() -> u32 { STM.r32(CNT) }
pub fn set_count(v: u32) { STM.w32(CNT, v) }

/// Fire channel `n` when the counter reaches `at`.
pub fn set_compare(n: u8, at: u32) {
    let c = ch(n);
    STM.w32(c + CIR, 1);
    STM.w32(c + CMP, at);
    STM.w32(c + CCR, 1);
}
pub fn compare(n: u8) -> u32 { STM.r32(ch(n) + CMP) }
pub fn disable_compare(n: u8) { STM.w32(ch(n) + CCR, 0) }
pub fn pending(n: u8) -> bool { STM.r32(ch(n) + CIR) & 1 != 0 }
pub fn clear(n: u8) { STM.w32(ch(n) + CIR, 1) }

/// Busy-wait `ticks` counts.
pub fn delay(ticks: u32) {
    let t0 = now();
    while now().wrapping_sub(t0) < ticks {}
}

/// Purpose: Advance channel `n` by `period` from its last compare value, skipping ahead if a period was missed.
/// Rationale: The flag is cleared before CMP is written so a match after the write is kept, and CNT is read
/// again after the write: if it already passed CMP, the channel would stay silent until the counter wraps.
/// Constraints: Missed periods are dropped, not replayed.
/// Reference: plans/20261223_005339_stm-rearm-lost-tick.md
pub fn rearm_periodic(n: u8, period: u32) {
    let reached = |at: u32| now().wrapping_sub(at) < 0x8000_0000;
    clear(n);
    let mut next = compare(n).wrapping_add(period);
    if reached(next) {
        next = now().wrapping_add(period);
    }
    STM.w32(ch(n) + CMP, next);
    while reached(next) && !pending(n) {
        next = now().wrapping_add(period);
        STM.w32(ch(n) + CMP, next);
    }
}
