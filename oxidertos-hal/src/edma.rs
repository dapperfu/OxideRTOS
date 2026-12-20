//! Purpose: Move data between memory and peripherals without the core, using eDMA channels routed by DMAMUX.
//! Rationale: One TCD per transfer covers memory copies and peripheral FIFOs (DSPI, LINFlexD, ADC); scatter-gather is left out.
//! Assumptions: eDMA at 0xFC0A_0000 with 32 channels; DMAMUX_0 feeds channels 0..15, DMAMUX_1 channels 16..31.
//! Constraints: Polled completion by default; DMAMUX base for DMAMUX_1 and source numbers must be checked in the RM.
//! Reference: plans/20261219_222301_devkit-mpc5744p-hal-remaining-blocks.md
use crate::reg::Block;

const EDMA: Block = Block(0xFC0A_0000);
const CR: usize = 0x00;
const ES: usize = 0x04;
const ERQ: usize = 0x0C;
const CERQ: usize = 0x1A;
const SERQ: usize = 0x1B;
const CDNE: usize = 0x1C;
const SSRT: usize = 0x1D;
const CERR: usize = 0x1E;
const CINT: usize = 0x1F;
const INT: usize = 0x24;
const ERR: usize = 0x2C;
const DCHPRI: usize = 0x100;
const TCD: usize = 0x1000;

const SADDR: usize = 0x00;
const SOFF: usize = 0x04;
const ATTR: usize = 0x06;
const NBYTES: usize = 0x08;
const SLAST: usize = 0x0C;
const DADDR: usize = 0x10;
const CITER: usize = 0x14;
const DOFF: usize = 0x16;
const DLAST: usize = 0x18;
const BITER: usize = 0x1C;
const CSR: usize = 0x1E;

const CSR_INTMAJOR: u16 = 1 << 1;
const CSR_DREQ: u16 = 1 << 3;
const CSR_ACTIVE: u16 = 1 << 6;
const CSR_DONE: u16 = 1 << 7;

pub const NUM_CHANNELS: u8 = 32;

const DMAMUX_0: Block = Block(0xFFF6_C000);
const DMAMUX_1: Block = Block(0xFBF6_C000);
const CHCFG_ENBL: u8 = 1 << 7;

/// Transfer element size.
#[derive(Clone, Copy)]
#[repr(u16)]
pub enum Size { B8 = 0, B16 = 1, B32 = 2 }

#[derive(Clone, Copy)]
pub struct Transfer {
    pub src: u32,
    pub dst: u32,
    pub size: Size,
    /// Address step after each element; 0 for a peripheral register.
    pub src_step: i16,
    pub dst_step: i16,
    /// Elements per request (minor loop).
    pub per_request: u16,
    /// Requests until done (major loop), 1..=32767.
    pub requests: u16,
    pub irq_on_done: bool,
}

/// Round-robin arbitration, halt on error, debug freeze.
pub fn init() {
    EDMA.w32(CR, (1 << 2) | (1 << 4) | (1 << 1)); // ERCA, HOE, EDBG
    for ch in 0..NUM_CHANNELS { EDMA.w8(DCHPRI + (ch as usize ^ 3), ch & 0xF); }
}

/// Route a peripheral request source to `ch`. `source` is the DMAMUX slot from the RM table.
pub fn route(ch: u8, source: u8) {
    let (mux, slot) = if ch < 16 { (DMAMUX_0, ch) } else { (DMAMUX_1, ch - 16) };
    mux.w8(slot as usize, 0);
    mux.w8(slot as usize, CHCFG_ENBL | (source & 0x3F));
}

fn tcd(ch: u8) -> usize { TCD + 32 * ch as usize }

/// Load the TCD for `ch`. Does not start it.
pub fn configure(ch: u8, t: &Transfer) {
    let o = tcd(ch);
    let bytes = 1u32 << (t.size as u16);
    let s = t.size as u16;
    EDMA.w16(o + CSR, 0);
    EDMA.w32(o + SADDR, t.src);
    EDMA.w16(o + SOFF, t.src_step as u16);
    EDMA.w16(o + ATTR, (s << 8) | s);
    EDMA.w32(o + NBYTES, bytes * t.per_request.max(1) as u32);
    EDMA.w32(o + SLAST, 0);
    EDMA.w32(o + DADDR, t.dst);
    EDMA.w16(o + CITER, t.requests.clamp(1, 0x7FFF));
    EDMA.w16(o + DOFF, t.dst_step as u16);
    EDMA.w32(o + DLAST, 0);
    EDMA.w16(o + BITER, t.requests.clamp(1, 0x7FFF));
    EDMA.w16(o + CSR, CSR_DREQ | if t.irq_on_done { CSR_INTMAJOR } else { 0 });
}

/// Let the routed peripheral drive `ch`.
pub fn enable_requests(ch: u8) { EDMA.w8(SERQ, ch) }
pub fn disable_requests(ch: u8) { EDMA.w8(CERQ, ch) }
/// Start `ch` from software (memory-to-memory).
pub fn start(ch: u8) { EDMA.w8(SSRT, ch) }

pub fn is_done(ch: u8) -> bool { EDMA.r16(tcd(ch) + CSR) & CSR_DONE != 0 }
pub fn is_active(ch: u8) -> bool { EDMA.r16(tcd(ch) + CSR) & CSR_ACTIVE != 0 }
pub fn clear_done(ch: u8) { EDMA.w8(CDNE, ch); EDMA.w8(CINT, ch); }
pub fn requests_enabled() -> u32 { EDMA.r32(ERQ) }

#[derive(Clone, Copy, Debug)]
pub struct DmaError(pub u32);

pub fn error() -> Option<DmaError> {
    let es = EDMA.r32(ES);
    (es & (1 << 31) != 0).then_some(DmaError(es))
}
pub fn clear_error(ch: u8) { EDMA.w8(CERR, ch) }
pub fn interrupts_pending() -> u32 { EDMA.r32(INT) }
pub fn errors_pending() -> u32 { EDMA.r32(ERR) }

/// Blocking memory copy on `ch`, 32-bit elements. Both slices must be word aligned.
pub fn memcpy32(ch: u8, dst: &mut [u32], src: &[u32]) -> Result<(), DmaError> {
    let n = dst.len().min(src.len()) as u16;
    if n == 0 { return Ok(()); }
    configure(ch, &Transfer {
        src: src.as_ptr() as u32, dst: dst.as_mut_ptr() as u32, size: Size::B32,
        src_step: 4, dst_step: 4, per_request: n, requests: 1, irq_on_done: false,
    });
    clear_done(ch);
    start(ch);
    while !is_done(ch) { if let Some(e) = error() { return Err(e); } }
    clear_done(ch);
    Ok(())
}
