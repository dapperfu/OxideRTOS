//! Purpose: Route peripheral interrupt sources to Rust handlers with per-source priority.
//! Rationale: Software vector mode keeps one IVOR4 entry in the RTOS port; that entry calls `dispatch`, which looks the vector up in a table.
//! Assumptions: Core 0 only. The OxideRTOS port owns IVOR4 and MSR[EE]; this module never sets MSR bits.
//! Constraints: Handlers must be registered before their source is enabled; registration is not interrupt-safe.
//! Reference: plans/20261219_222301_devkit-mpc5744p-hal-remaining-blocks.md
use core::cell::UnsafeCell;
use crate::reg::Block;

const INTC: Block = Block(0xFC04_0000);
const BCR: usize = 0x00;
const CPR0: usize = 0x10;
const IACKR0: usize = 0x20;
const EOIR0: usize = 0x30;
const SSCIR: usize = 0x40;
const PSR: usize = 0x60;

/// Vector table size. Covers every MPC5744P source.
pub const NUM_SOURCES: usize = 1024;
const PSR_CORE0: u16 = 0x8000;

pub type Handler = fn();

struct Table(UnsafeCell<[Option<Handler>; NUM_SOURCES]>);
// SAFETY: written only during single-threaded setup; read from interrupt context afterwards.
unsafe impl Sync for Table {}
static TABLE: Table = Table(UnsafeCell::new([None; NUM_SOURCES]));

/// Software vector mode, accept all priorities.
pub fn init() {
    INTC.w32(BCR, 0);
    INTC.w32(CPR0, 0);
}

/// Install `h` for `source`, set its priority (1..=15; 0 masks it) and route it to core 0.
pub fn register(source: u16, priority: u8, h: Handler) {
    let s = source as usize;
    assert!(s < NUM_SOURCES);
    // SAFETY: see `Table`; caller registers before enabling the source.
    unsafe { (*TABLE.0.get())[s] = Some(h) };
    set_priority(source, priority);
}

pub fn set_priority(source: u16, priority: u8) {
    let v = if priority == 0 { 0 } else { PSR_CORE0 | (priority as u16 & 0xF) };
    INTC.w16(PSR + 2 * source as usize, v);
}

pub fn disable(source: u16) { INTC.w16(PSR + 2 * source as usize, 0) }

/// Only interrupts above `level` are taken.
pub fn set_current_priority(level: u8) { INTC.w32(CPR0, level as u32 & 0xF) }
pub fn current_priority() -> u8 { (INTC.r32(CPR0) & 0xF) as u8 }

/// Raise software interrupt 0..=31 (sources 0..=31).
pub fn software_trigger(n: u8) { INTC.w8(SSCIR + n as usize, 0x02) }
pub fn software_clear(n: u8) { INTC.w8(SSCIR + n as usize, 0x01) }

/// Call from the IVOR4 handler. Acknowledges, runs the handler, then ends the interrupt.
/// Returns the vector that was served.
pub fn dispatch() -> u16 {
    let vec = ((INTC.r32(IACKR0) >> 2) & 0x3FF) as u16;
    // SAFETY: read-only access after setup.
    if let Some(h) = unsafe { (*TABLE.0.get())[vec as usize] } { h() }
    INTC.w32(EOIR0, 0);
    vec
}

/// Source numbers used by this HAL (RM interrupt vector table).
pub mod src {
    pub const SWT_0: u16 = 32;
    pub const STM_0_CH0: u16 = 36;
    pub const STM_0_CH1: u16 = 37;
    pub const STM_0_CH2: u16 = 38;
    pub const STM_0_CH3: u16 = 39;
    pub const EDMA_ERR: u16 = 52;
    pub const EDMA_CH0: u16 = 53; // channels 0..31 follow
    pub const PIT_CH0: u16 = 226; // channels 0..3 follow
}
