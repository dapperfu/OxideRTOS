//! LINFlexD in UART mode, 8N1, polled.
use crate::reg::Block;

#[derive(Clone, Copy)]
pub struct Uart(Block);
/// Purpose: LINFlexD module bases.
/// Rationale: Taken from NXP's header; the earlier values (0xFFE8_C000, 0xFBE8_C000) were neither module,
///   so UART init waited forever for INIT mode.
/// Reference: MPC5744P.h (NXP DEVKIT-MPC5744P examples), LINFlexD_0 0xFBE84000, LINFlexD_1 0xFFE90000
/// Reference: plans/20261223_092415_vendor-turn-signal-port.md
pub const LINFLEXD_0: Uart = Uart(Block(0xFBE8_4000));
pub const LINFLEXD_1: Uart = Uart(Block(0xFFE9_0000));

const LINCR1: usize = 0x00;
const LINIER: usize = 0x04;
const LINSR: usize = 0x08;
const UARTCR: usize = 0x10;
const UARTSR: usize = 0x14;
const LINFBRR: usize = 0x24;
const LINIBRR: usize = 0x28;
const BDRL: usize = 0x38;
const BDRM: usize = 0x3C;

const INIT: u32 = 1 << 0;
const SLEEP: u32 = 1 << 1;
const UART: u32 = 1 << 0;
const WL0: u32 = 1 << 1;
const TXEN: u32 = 1 << 4;
const RXEN: u32 = 1 << 5;
const DTFTFF: u32 = 1 << 1;
const DRFRFE: u32 = 1 << 2;

impl Uart {
    /// `clk_hz` is the LIN_CLK feeding the module.
    pub fn init(self, clk_hz: u32, baud: u32) {
        let b = self.0;
        b.m32(LINCR1, SLEEP, INIT);
        while (b.r32(LINSR) >> 12) & 0xF != 1 {} // LINS = INIT
        b.w32(UARTCR, UART);
        b.w32(UARTCR, UART | WL0 | TXEN | RXEN);
        let mant = clk_hz / (16 * baud);
        let frac = ((clk_hz % (16 * baud)) * 16 + 8 * baud) / (16 * baud);
        b.w32(LINIBRR, mant);
        b.w32(LINFBRR, frac.min(15));
        b.w32(LINIER, 0);
        b.w32(UARTSR, 0xFFFF_FFFF);
        b.m32(LINCR1, INIT, 0);
    }

    /// Purpose: UART init with the divider registers given, in NXP's register sequence.
    /// Rationale: NXP's examples write LINIBRR/LINFBRR directly (19200 baud at 80 MHz: 260 and 6), where
    ///   `init` rounds the fraction to 7; a port that must match them writes the same values.
    /// Assumptions: LIN_CLK already runs; 8 data bits, no parity, Tx and Rx on (UARTCR 0x33).
    /// Reference: DEVKIT-MPC5744P-Examples LINFlexD_UART_MPC5744P, Turn_Signal_MPC5744P src/uart.c
    /// Reference: plans/20261223_092415_vendor-turn-signal-port.md
    pub fn init_registers(self, ibr: u32, fbr: u32) {
        let b = self.0;
        b.w32(LINCR1, 0x0081); // SLEEP=0, INIT=1
        while (b.r32(LINSR) >> 12) & 0xF != 1 {} // LINS = INIT
        b.w32(UARTCR, UART); // UART bit first, to unlock the others
        b.w32(UARTCR, UART | WL0 | TXEN | RXEN);
        b.w32(LINFBRR, fbr);
        b.w32(LINIBRR, ibr);
        b.w32(LINCR1, 0x0080); // INIT=0: normal mode
    }

    pub fn write_byte(self, byte: u8) {
        let b = self.0;
        b.w8(BDRL + 3, byte);
        while b.r32(UARTSR) & DTFTFF == 0 {}
        b.w32(UARTSR, DTFTFF);
    }

    pub fn try_read(self) -> Option<u8> {
        let b = self.0;
        if b.r32(UARTSR) & DRFRFE == 0 { return None; }
        let v = b.r8(BDRM + 3);
        b.w32(UARTSR, DRFRFE);
        Some(v)
    }

    pub fn read_byte(self) -> u8 { loop { if let Some(v) = self.try_read() { return v; } } }
    pub fn write_all(self, data: &[u8]) { for &x in data { self.write_byte(x) } }
}

impl core::fmt::Write for Uart {
    fn write_str(&mut self, s: &str) -> core::fmt::Result { self.write_all(s.as_bytes()); Ok(()) }
}
