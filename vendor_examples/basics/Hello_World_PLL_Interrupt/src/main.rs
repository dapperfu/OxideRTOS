//! Rust port of NXP's basics/Hello_World_PLL_Interrupt on oxidertos-hal.
//!
//! PIT_0 channels 0, 1 and 2 toggle the red, green and blue LED every 1 s, 0.5 s and 0.25 s; every
//! fourth channel 0 interrupt raises software interrupt 1, which toggles PA0. The C example
//! (HelloWorldPLLInterrupt.c, pit.c, gpio.c, mode_entry.c) is the gold standard.
//!
//! Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
//!
//! UNTRACED DEMO — not part of the OxideRTOS requirements baseline or qualified build.
#![no_std]
#![no_main]

use core::sync::atomic::{AtomicU8, Ordering};
use oxidertos_hal::{board, clock, intc, mc_me, pit, siul2};
use vendor_rt as _;

// project.h pins.
const PA0: u16 = 0;
const PC10: u16 = 2 * 16 + 10;
const PC14: u16 = 2 * 16 + 14;
const LED1: u16 = board::LED_RED.0;
const LED2: u16 = board::LED_GREEN.0;
const LED3: u16 = board::LED_BLUE.0;
const LED4: u16 = PA0;

// pit.c: LDVAL in PIT clocks (40 MHz) and INTC priorities (PSR 0x800A, 0x8009, 0x800B); SW_INT_1 at 15.
const PIT0_LDVAL: u32 = 40_000_000;
const PIT1_LDVAL: u32 = 20_000_000;
const PIT2_LDVAL: u32 = 10_000_000;
const SW_INT_1: u16 = 1;

/// PIT0_isr's counter of channel 0 interrupts.
static COUNTER: AtomicU8 = AtomicU8::new(0);

fn toggle(pin: u16) {
    siul2::toggle(pin);
}

/// HelloWorldPLLInterrupt.c PIT0_isr: LED1, and software interrupt 1 every fourth time.
fn pit0_isr() {
    let n = COUNTER.load(Ordering::Relaxed) + 1;
    toggle(LED1);
    if n == 4 {
        COUNTER.store(0, Ordering::Relaxed);
        intc::software_trigger(1);
    } else {
        COUNTER.store(n, Ordering::Relaxed);
    }
    pit::clear(0);
}
fn pit1_isr() {
    toggle(LED2);
    pit::clear(1);
}
fn pit2_isr() {
    toggle(LED3);
    pit::clear(2);
}
fn sw_int_1_isr() {
    toggle(LED4);
    intc::software_clear(1);
}

/// Every external interrupt, from `oxide_external_isr` in the boot file.
#[no_mangle]
extern "C" fn oxide_on_tick() {
    let _ = intc::dispatch();
}

/// gpio.c initGPIO: GPIO function, output on and input off (SSS 0, OBE 1, IBE 0) for the LEDs, PA0, PC10
/// and PC14; input for the buttons; LEDs and PA0 off (high), PC10/PC14 low.
fn init_gpio() {
    for (pin, level) in [(LED1, true), (LED2, true), (LED3, true), (LED4, true)] {
        siul2::mscr_modify(pin, 0xF | siul2::IBE, siul2::OBE);
        siul2::set(pin, level);
    }
    for sw in [board::SW1.0, board::SW2.0] {
        siul2::mscr_modify(sw, 0xF | siul2::OBE, siul2::IBE);
    }
    for pin in [PC10, PC14] {
        siul2::mscr_modify(pin, 0xF | siul2::IBE, siul2::OBE);
        siul2::set(pin, false);
    }
}

/// Purpose: HelloWorldPLLInterrupt.c main.
/// Rationale: Same order as C: xcptn_xmpl, peri_clock_gating (PIT_0), system160mhz, initGPIO, PIT on
///   and frozen, channels 0-2 with their priorities, SW_INT_1 at priority 15, PIT unfrozen.
///   `pit::start` writes ticks - 1 to LDVAL, so ticks + 1 gives C's LDVAL.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
#[no_mangle]
extern "C" fn _start() -> ! {
    intc::init();
    vendor_rt::enable_interrupts();

    mc_me::set_run_pc(0, 0x0000_0000);
    mc_me::set_run_pc(1, 0x0000_00FE);
    mc_me::gate(mc_me::pctl::PIT_0, 1);
    let _ = clock::init(clock::Pll0::MHZ160_FROM_40, board::XOSC_HZ);

    init_gpio();

    pit::enable(true);
    intc::register(intc::src::PIT_CH0, 10, pit0_isr);
    pit::start(0, PIT0_LDVAL + 1, true);
    intc::register(intc::src::PIT_CH0 + 1, 9, pit1_isr);
    pit::start(1, PIT1_LDVAL + 1, true);
    intc::register(intc::src::PIT_CH0 + 2, 11, pit2_isr);
    pit::start(2, PIT2_LDVAL + 1, true);
    intc::register(SW_INT_1, 15, sw_int_1_isr);
    pit::enable(false);

    let mut counter: u32 = 0;
    loop {
        counter = counter.wrapping_add(1);
        // SAFETY: a volatile write to a local keeps the counting loop of the C example.
        unsafe { core::ptr::write_volatile(&mut counter, counter) };
    }
}
