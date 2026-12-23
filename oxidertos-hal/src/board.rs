//! DEVKIT-MPC5744P pin assignments and bring-up helpers.
//! Pin numbers and ALT/IMCR values from memory of the board schematic: verify.
use crate::{clock, flexcan, intc, linflexd, mc_me, swt, siul2::{self, Pin}};

const fn pin(port: u8, bit: u8) -> u16 { port as u16 * 16 + bit as u16 }
const PB: u8 = 1;
const PC: u8 = 2;
const PF: u8 = 5;

/// RGB LED, active low.
pub const LED_RED: Pin = Pin(pin(PC, 11));
pub const LED_GREEN: Pin = Pin(pin(PC, 12));
pub const LED_BLUE: Pin = Pin(pin(PC, 13));

/// Purpose: User switches SW1 and SW2; a pad reads high while its switch is pressed.
/// Rationale: Each switch pulls to 3V3_SR2 and has a 10 k resistor to ground on the board, so no internal pull.
/// Reference: QEMU fork docs/system/ppc/devkit-mpc5744p.rst (SCH-29333 Rev. E1), SW1 PF12, SW2 PF13
/// Reference: plans/20261223_015447_can-switches-0x111.md
pub const SW1: Pin = Pin(pin(PF, 12));
pub const SW2: Pin = Pin(pin(PF, 13));

pub const CAN0_TX: u16 = pin(PB, 0);
pub const CAN0_RX: u16 = pin(PB, 1);
pub const UART0_TX: u16 = pin(PB, 2);
pub const UART0_RX: u16 = pin(PB, 3);

/// Purpose: IMCR index that routes CAN0_RX; SSS 2 selects PB1.
/// Reference: DEVKIT-MPC5744P-Examples FlexCAN_MPC5744P/src/can.c, SIUL2.IMCR[32].B.SSS = 0b0010
/// Reference: plans/20261223_011952_can-heartbeat-4b3.md
const IMCR_CAN0_RX: u16 = 32;
const IMCR_LIN0_RX: u16 = 165;

/// Gate on every peripheral this HAL drives.
pub fn enable_peripheral_clocks() {
    use mc_me::pctl::*;
    mc_me::enable_run_pc0_all();
    for p in [
        PIT_0, FLEXPWM_0, FLEXPWM_1, ETIMER_0, ETIMER_1, ETIMER_2, CTU_0, CTU_1,
        ADC_0, ADC_1, ADC_2, ADC_3, DSPI_0, DSPI_1, DSPI_2, DSPI_3,
        LINFLEX_0, LINFLEX_1, FLEXCAN_0, FLEXCAN_1, FLEXCAN_2,
    ] { mc_me::gate_on(p); }
    mc_me::apply();
}

pub fn leds() {
    for l in [LED_RED, LED_GREEN, LED_BLUE] { l.into_output().set_high(); }
}

/// SW1 and SW2 as inputs.
pub fn switches() {
    for s in [SW1, SW2] { s.into_input(false); }
}

/// CAN0 on the on-board transceiver.
pub fn can0(t: flexcan::Timing) -> flexcan::FlexCan {
    siul2::output(CAN0_TX, 1);
    siul2::input(CAN0_RX, false);
    siul2::imcr(IMCR_CAN0_RX, 2);
    let c = flexcan::FLEXCAN_0;
    c.init(t, false, false);
    c
}

/// UART0 to the OpenSDA virtual COM port.
pub fn uart0(clk_hz: u32, baud: u32) -> linflexd::Uart {
    siul2::output(UART0_TX, 1);
    siul2::input(UART0_RX, false);
    siul2::imcr(IMCR_LIN0_RX, 2);
    let u = linflexd::LINFLEXD_0;
    u.init(clk_hz, baud);
    u
}

const PD: u8 = 3;
pub const UART1_TX: u16 = pin(PD, 9);
pub const UART1_RX: u16 = pin(PD, 12);
const IMCR_LIN1_RX: u16 = 166;

/// Purpose: LINFlexD_1 on the OpenSDA virtual serial port, NXP's pins and divider registers.
/// Rationale: NXP's examples use LINFlexD_1 (PD9 TX ALT2, PD12 RX via IMCR[166] = 2) with explicit LINIBRR/LINFBRR.
/// Reference: DEVKIT-MPC5744P-Examples Turn_Signal_MPC5744P src/uart.c
/// Reference: plans/20261223_092415_vendor-turn-signal-port.md
pub fn uart1(ibr: u32, fbr: u32) -> linflexd::Uart {
    siul2::output(UART1_TX, 2);
    siul2::input(UART1_RX, false);
    siul2::imcr(IMCR_LIN1_RX, 2);
    let u = linflexd::LINFLEXD_1;
    u.init_registers(ibr, fbr);
    u
}

/// Purpose: Bring the DEVKIT from reset to a usable state in one call.
/// Rationale: Order matters: the watchdog goes first so slow setup can't trip it, peripheral gates before the clock switch so one mode transition applies both.
/// Assumptions: Called once, from the reset path, before any task or interrupt runs. SWT is not hard-locked.
/// Constraints: Leaves the watchdog off and FCCU untouched; enable them afterwards if the application needs them.
/// Reference: plans/20261219_222301_devkit-mpc5744p-hal-remaining-blocks.md
pub fn init() -> clock::Clocks {
    let _ = swt::disable();
    enable_peripheral_clocks();
    let clocks = clock::init(clock::Pll0::MHZ200_FROM_40, XOSC_HZ);
    intc::init();
    leds();
    switches();
    clocks
}

/// On-board crystal.
pub const XOSC_HZ: u32 = 40_000_000;
