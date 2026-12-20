//! Purpose: Control the software watchdog so code either services it or turns it off on purpose.
//! Rationale: SWT_0 can be enabled out of reset by flash configuration; a HAL that ignores it resets mid-bring-up.
//! Assumptions: Soft lock (SLK) is set out of reset and cleared by the 0xC520/0xD928 unlock sequence; hard lock (HLK) is not set.
//! Constraints: Fixed-service mode only (keyed service sequence 0xA602/0xB480).
//! Reference: plans/20261219_222301_devkit-mpc5744p-hal-remaining-blocks.md
use crate::reg::Block;

const SWT: Block = Block(0xFC05_0000);
const CR: usize = 0x00;
const IR: usize = 0x04;
const TO: usize = 0x08;
const WN: usize = 0x0C;
const SR: usize = 0x10;
const CO: usize = 0x14;

const CR_WEN: u32 = 1 << 0;
const CR_FRZ: u32 = 1 << 1;
const CR_SLK: u32 = 1 << 4;
const CR_HLK: u32 = 1 << 5;
const CR_ITR: u32 = 1 << 6; // first timeout raises interrupt, second resets
const CR_WND: u32 = 1 << 7;
const CR_RIA: u32 = 1 << 8;
const CR_MAP_ALL: u32 = 0xFF << 24;

#[derive(Debug)]
pub struct Locked;

fn unlock() -> Result<(), Locked> {
    if SWT.r32(CR) & CR_HLK != 0 { return Err(Locked); }
    SWT.w32(SR, 0xC520);
    SWT.w32(SR, 0xD928);
    if SWT.r32(CR) & CR_SLK != 0 { Err(Locked) } else { Ok(()) }
}

/// Turn the watchdog off.
pub fn disable() -> Result<(), Locked> {
    unlock()?;
    SWT.m32(CR, CR_WEN, 0);
    Ok(())
}

#[derive(Clone, Copy)]
pub struct Config {
    /// Timeout in watchdog clock (IRCOSC, 16 MHz) cycles. Minimum 0x100.
    pub timeout: u32,
    /// Window start in cycles, or `None` for no window.
    pub window: Option<u32>,
    /// Interrupt on first timeout, reset on second.
    pub interrupt_first: bool,
    pub freeze_in_debug: bool,
}

/// Configure and enable, then soft-lock.
pub fn enable(cfg: Config) -> Result<(), Locked> {
    unlock()?;
    SWT.m32(CR, CR_WEN, 0);
    SWT.w32(TO, cfg.timeout.max(0x100));
    SWT.w32(WN, cfg.window.unwrap_or(0));
    SWT.w32(IR, 1);
    let cr = CR_MAP_ALL | CR_RIA | CR_SLK | CR_WEN
        | if cfg.window.is_some() { CR_WND } else { 0 }
        | if cfg.interrupt_first { CR_ITR } else { 0 }
        | if cfg.freeze_in_debug { CR_FRZ } else { 0 };
    SWT.w32(CR, cr);
    Ok(())
}

/// Service (kick) the watchdog.
pub fn service() {
    SWT.w32(SR, 0xA602);
    SWT.w32(SR, 0xB480);
}

pub fn remaining() -> u32 { SWT.r32(CO) }
pub fn timed_out_once() -> bool { SWT.r32(IR) & 1 != 0 }
pub fn clear_interrupt() { SWT.w32(IR, 1) }
pub fn is_enabled() -> bool { SWT.r32(CR) & CR_WEN != 0 }
