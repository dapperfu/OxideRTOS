//! FlexCAN: classic CAN 2.0B, 64 message buffers, polled.
use crate::reg::Block;

#[derive(Clone, Copy)]
pub struct FlexCan(Block);
pub const FLEXCAN_0: FlexCan = FlexCan(Block(0xFFEC_0000));
/// Purpose: FlexCAN_1 and FlexCAN_2 register blocks.
/// Reference: MPC5744P.h (NXP DEVKIT-MPC5744P examples), CAN_1 at 0xFFEC4000, CAN_2 at 0xFFEC8000
/// Reference: plans/20261223_011824_flexcan-base-addresses.md
pub const FLEXCAN_1: FlexCan = FlexCan(Block(0xFFEC_4000));
pub const FLEXCAN_2: FlexCan = FlexCan(Block(0xFFEC_8000));

const MCR: usize = 0x00;
const CTRL1: usize = 0x04;
const RXMGMASK: usize = 0x10;
const ESR1: usize = 0x20;
const IMASK1: usize = 0x28;
const IFLAG1: usize = 0x30;
const IFLAG2: usize = 0x2C;
const MB: usize = 0x80;
const RXIMR: usize = 0x880;

const MCR_MDIS: u32 = 1 << 31;
const MCR_FRZ: u32 = 1 << 30;
const MCR_HALT: u32 = 1 << 28;
const MCR_FRZACK: u32 = 1 << 24;
const MCR_LPMACK: u32 = 1 << 20;
const MCR_SRXDIS: u32 = 1 << 17;
const MCR_IRMQ: u32 = 1 << 16;
const MCR_MAXMB: u32 = 0x7F;
const CTRL1_CLKSRC: u32 = 1 << 13;
const CTRL1_LPB: u32 = 1 << 12;
const CTRL1_SMP: u32 = 1 << 7;

const CODE_RX_INACTIVE: u32 = 0x0;
const CODE_RX_EMPTY: u32 = 0x4;
const CODE_TX_INACTIVE: u32 = 0x8;
const CODE_TX_DATA: u32 = 0xC;
const IDE: u32 = 1 << 21;
const SRR: u32 = 1 << 22;
const RTR: u32 = 1 << 20;

pub const NUM_MB: u8 = 64;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Id { Standard(u16), Extended(u32) }

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub id: Id,
    pub rtr: bool,
    pub len: u8,
    pub data: [u8; 8],
}

impl Frame {
    pub fn new(id: Id, data: &[u8]) -> Self {
        let mut d = [0u8; 8];
        let n = data.len().min(8);
        d[..n].copy_from_slice(&data[..n]);
        Frame { id, rtr: false, len: n as u8, data: d }
    }
}

/// Bit timing. Bit time = (1 + PROPSEG+1 + PSEG1+1 + PSEG2+1) tq, tq = clk / (PRESDIV+1).
#[derive(Clone, Copy)]
/// `smp`: three samples per bit (CTRL1.SMP) instead of one.
pub struct Timing { pub presdiv: u8, pub propseg: u8, pub pseg1: u8, pub pseg2: u8, pub rjw: u8, pub smp: bool }

impl Timing {
    /// 500 kbit/s from a 40 MHz clock (XOSC on the DEVKIT): 16 tq, 87.5% sample point.
    pub const K500_40MHZ: Timing = Timing { presdiv: 4, propseg: 5, pseg1: 6, pseg2: 1, rjw: 1, smp: false };
    /// 1 Mbit/s from 40 MHz: presdiv 4 -> 8 MHz tq, 8 tq/bit, 75% sample point.
    pub const M1_40MHZ: Timing = Timing { presdiv: 4, propseg: 2, pseg1: 1, pseg2: 1, rjw: 1, smp: false };
    /// 250 kbit/s from 40 MHz.
    pub const K250_40MHZ: Timing = Timing { presdiv: 9, propseg: 5, pseg1: 6, pseg2: 1, rjw: 1, smp: false };
    /// Purpose: 500 kbit/s from 40 MHz as NXP's DEVKIT examples set it: CTRL1 = 0x04DB0086.
    /// Rationale: 16 tq (1 + 7 + 4 + 4), sample point 75 %, three samples per bit, RJW 4.
    /// Reference: NXP DEVKIT-MPC5744P examples, Buttons_Pot_CAN_MPC5744P/src/can.c can_init()
    /// Reference: plans/20261223_024108_vendor-examples-rust-ports.md
    pub const NXP_K500_40MHZ: Timing = Timing { presdiv: 4, propseg: 6, pseg1: 3, pseg2: 3, rjw: 3, smp: true };
}

#[derive(Clone, Copy, Debug)]
pub enum Error { Busy, Bus(u32) }

impl FlexCan {
    fn mb(n: u8) -> usize { MB + 16 * n as usize }

    fn freeze(self) {
        let b = self.0;
        b.m32(MCR, 0, MCR_FRZ | MCR_HALT);
        while b.r32(MCR) & MCR_FRZACK == 0 {}
    }
    fn unfreeze(self) {
        let b = self.0;
        b.m32(MCR, MCR_HALT, 0);
        while b.r32(MCR) & MCR_FRZACK != 0 {}
    }

    /// Reset and start the controller. `periph_clock` selects the bus clock instead of XOSC.
    pub fn init(self, t: Timing, periph_clock: bool, loopback: bool) {
        let b = self.0;
        b.m32(MCR, 0, MCR_MDIS);
        while b.r32(MCR) & MCR_LPMACK == 0 {}
        b.m32(CTRL1, CTRL1_CLKSRC, if periph_clock { CTRL1_CLKSRC } else { 0 });
        /* Purpose: Leave disable mode straight into freeze, as NXP's FlexCAN example does.
         * Rationale: No SOFTRST: QEMU's soft reset restores MDIS and FRZACK never sets.
         * Every register used here is written below, so a soft reset adds nothing.
         * Reference: DEVKIT-MPC5744P-Examples FlexCAN_MPC5744P/src/can.c
         * Reference: plans/20261223_011952_can-heartbeat-4b3.md */
        b.m32(MCR, MCR_MDIS, 0);
        while b.r32(MCR) & MCR_LPMACK != 0 {}
        self.freeze();
        b.w32(MCR, MCR_FRZ | MCR_HALT | MCR_SRXDIS | MCR_IRMQ | (MCR_MAXMB & (NUM_MB as u32 - 1)));
        b.w32(
            CTRL1,
            ((t.presdiv as u32) << 24) | ((t.rjw as u32 & 3) << 22) | ((t.pseg1 as u32 & 7) << 19)
                | ((t.pseg2 as u32 & 7) << 16) | (t.propseg as u32 & 7)
                | if periph_clock { CTRL1_CLKSRC } else { 0 }
                | if loopback { CTRL1_LPB } else { 0 }
                | if t.smp { CTRL1_SMP } else { 0 },
        );
        for n in 0..NUM_MB {
            let o = Self::mb(n);
            for w in 0..4 { b.w32(o + 4 * w, 0); }
            b.w32(RXIMR + 4 * n as usize, 0xFFFF_FFFF);
        }
        b.w32(RXMGMASK, 0xFFFF_FFFF);
        b.w32(IMASK1, 0);
        b.w32(IFLAG1, 0xFFFF_FFFF);
        b.w32(IFLAG2, 0xFFFF_FFFF);
        self.unfreeze();
    }

    fn id_word(id: Id) -> (u32, bool) {
        match id {
            Id::Standard(s) => (((s as u32) & 0x7FF) << 18, false),
            Id::Extended(e) => (e & 0x1FFF_FFFF, true),
        }
    }

    /// Arm `mb` to receive `id` with `mask` (1 = must match). Requires freeze for RXIMR.
    pub fn configure_rx(self, mb: u8, id: Id, mask: u32) {
        let b = self.0;
        let o = Self::mb(mb);
        let (idw, ext) = Self::id_word(id);
        self.freeze();
        let m = if ext { mask & 0x1FFF_FFFF } else { (mask & 0x7FF) << 18 };
        b.w32(RXIMR + 4 * mb as usize, m);
        self.unfreeze();
        b.w32(o, CODE_RX_INACTIVE << 24);
        b.w32(o + 4, idw);
        b.w32(o, (CODE_RX_EMPTY << 24) | if ext { IDE } else { 0 });
    }

    /// Purpose: Take back a TX mailbox whose frame is still waiting, as NXP's flexcan0_inactivate.
    /// Rationale: Returns true when the mailbox held a pending frame and is now inactive; false when it
    ///   had already been sent (or was never loaded), so the caller knows whether a completion will come.
    /// Reference: DEVKIT-MPC5744P-Examples basics/Heartbeat/src/flexcan0.c flexcan0_inactivate
    /// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
    pub fn abort_tx(self, mb: u8) -> bool {
        let o = Self::mb(mb);
        if (self.0.r32(o) >> 24) & 0xF != CODE_TX_DATA { return false; }
        self.0.w32(o, CODE_TX_INACTIVE << 24);
        true
    }
    pub fn configure_tx(self, mb: u8) { self.0.w32(Self::mb(mb), CODE_TX_INACTIVE << 24) }

    /// Queue a frame on `mb`. Fails if the buffer is still transmitting.
    pub fn transmit(self, mb: u8, f: &Frame) -> Result<(), Error> {
        let b = self.0;
        let o = Self::mb(mb);
        if (b.r32(o) >> 24) & 0xF == CODE_TX_DATA { return Err(Error::Busy); }
        self.clear_flag(mb);
        b.w32(o, CODE_TX_INACTIVE << 24);
        let (idw, ext) = Self::id_word(f.id);
        b.w32(o + 4, idw);
        let d = &f.data;
        b.w32(o + 8, u32::from_be_bytes([d[0], d[1], d[2], d[3]]));
        b.w32(o + 12, u32::from_be_bytes([d[4], d[5], d[6], d[7]]));
        b.w32(
            o,
            (CODE_TX_DATA << 24) | if ext { IDE | SRR } else { 0 } | if f.rtr { RTR } else { 0 }
                | ((f.len.min(8) as u32) << 16),
        );
        Ok(())
    }

    fn flag_reg(mb: u8) -> (usize, u32) {
        if mb < 32 { (IFLAG1, 1 << mb) } else { (IFLAG2, 1 << (mb - 32)) }
    }
    pub fn flag(self, mb: u8) -> bool { let (r, m) = Self::flag_reg(mb); self.0.r32(r) & m != 0 }
    pub fn clear_flag(self, mb: u8) { let (r, m) = Self::flag_reg(mb); self.0.w32(r, m) }

    /// Read a received frame from `mb` if one is pending.
    pub fn receive(self, mb: u8) -> Option<Frame> {
        if !self.flag(mb) { return None; }
        let b = self.0;
        let o = Self::mb(mb);
        let cs = b.r32(o); // locks MB
        let idw = b.r32(o + 4);
        let w0 = b.r32(o + 8).to_be_bytes();
        let w1 = b.r32(o + 12).to_be_bytes();
        let _ = b.r32(0x08); // TIMER read unlocks MB
        self.clear_flag(mb);
        let id = if cs & IDE != 0 { Id::Extended(idw & 0x1FFF_FFFF) } else { Id::Standard(((idw >> 18) & 0x7FF) as u16) };
        let mut data = [0u8; 8];
        data[..4].copy_from_slice(&w0);
        data[4..].copy_from_slice(&w1);
        Some(Frame { id, rtr: cs & RTR != 0, len: ((cs >> 16) & 0xF).min(8) as u8, data })
    }

    pub fn error_status(self) -> u32 { self.0.r32(ESR1) }
    pub fn irq_enable(self, mask_lo: u32) { self.0.w32(IMASK1, mask_lo) }
}
