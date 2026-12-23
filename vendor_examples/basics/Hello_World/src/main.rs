//! Rust port of NXP's basics/Hello_World on oxidertos-hal.
//!
//! The red LED comes on and stays on; CLKOUT0 on PB6 carries the 16 MHz FIRC divided by 10 (1.6 MHz).
//! The C example (HelloWorld.c, gpio.c, platform_inits.c) is the gold standard.
//!
//! Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
//!
//! UNTRACED DEMO — not part of the OxideRTOS requirements baseline or qualified build.
#![no_std]
#![no_main]

use oxidertos_hal::{board, clock, intc, pflash, siul2};
use vendor_rt as _;

/// project.h: PB6, the CLKOUT0 pad.
const PB6: u16 = 16 + 6;
/// gpio.c clock_out_FIRC: PB6 MSCR = 0x02000001 (OBE, SSS 1: CLKOUT0).
const PB6_CLKOUT0: u32 = 0x0200_0001;

/// No interrupt source is enabled; the INTC is set up as the C xcptn_xmpl does.
#[no_mangle]
extern "C" fn oxide_on_tick() {
    let _ = intc::dispatch();
}

/// Purpose: HelloWorld.c main.
/// Rationale: Same calls in the same order: xcptn_xmpl, memory_config_16mhz, PC11 OBE, clock_out_FIRC.
///   PC11's output latch is 0 out of reset, so turning its output on lights the active-low red LED.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
#[no_mangle]
extern "C" fn _start() -> ! {
    intc::init();
    vendor_rt::enable_interrupts();
    pflash::memory_config(pflash::PFCR1_16MHZ);
    siul2::mscr_modify(board::LED_RED.0, 0, siul2::OBE);
    clock::clkout0(clock::clkout::FIRC, 9);
    siul2::mscr(PB6, PB6_CLKOUT0);
    let mut counter: u32 = 0;
    loop {
        counter = counter.wrapping_add(1);
        // SAFETY: a volatile write to a local keeps the counting loop of the C example.
        unsafe { core::ptr::write_volatile(&mut counter, counter) };
    }
}
