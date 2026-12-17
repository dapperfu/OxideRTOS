//! DEVKIT-MPC5744P pin assignments and bring-up helpers.
//! Pin numbers and ALT/IMCR values from memory of the board schematic: verify.
use crate::{flexcan, linflexd, mc_me, siul2::{self, Pin}};

const fn pin(port: u8, bit: u8) -> u16 { port as u16 * 16 + bit as u16 }
const PB: u8 = 1;
const PC: u8 = 2;

/// RGB LED, active low.
pub const LED_RED: Pin = Pin(pin(PC, 11));
pub const LED_GREEN: Pin = Pin(pin(PC, 12));
pub const LED_BLUE: Pin = Pin(pin(PC, 13));

pub const CAN0_TX: u16 = pin(PB, 0);
pub const CAN0_RX: u16 = pin(PB, 1);
pub const UART0_TX: u16 = pin(PB, 2);
pub const UART0_RX: u16 = pin(PB, 3);

const IMCR_CAN0_RX: u16 = 188;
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
