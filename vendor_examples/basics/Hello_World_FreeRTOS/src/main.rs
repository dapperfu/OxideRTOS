//! Rust port of NXP's basics/Hello_World_FreeRTOS on oxidertos-hal and OxideRTOS.
//!
//! Three tasks of equal priority toggle the red, green and blue LED every 2000, 1000 and 4000 ms, with
//! the same level on PA0, PA1 and PA2. The C example (src/main.c, mode_entry.c) is the gold standard.
//!
//! Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
//!
//! UNTRACED DEMO — not part of the OxideRTOS requirements baseline or qualified build.
#![no_std]
#![no_main]

use core::ffi::c_void;
use oxide_rtos::{vTaskDelay, vTaskStartScheduler};
use oxidertos_hal::{board, clock, intc, mc_me, siul2};
use vendor_rt as _;
use vendor_rtos::{create, Store, IDLE};

const LED_RED: u16 = board::LED_RED.0;
const LED_GREEN: u16 = board::LED_GREEN.0;
const LED_BLUE: u16 = board::LED_BLUE.0;
const PROBE_RED: u16 = 0; // PA0
const PROBE_GREEN: u16 = 1; // PA1
const PROBE_BLUE: u16 = 2; // PA2

const RED_DELAY_MS: u32 = 2000;
const GREEN_DELAY_MS: u32 = 1000;
const BLUE_DELAY_MS: u32 = 4000;
const TASK_STACK_WORDS: usize = 512;
const TASK_PRIORITY: u32 = IDLE + 1;

static RED: Store<TASK_STACK_WORDS> = Store::new();
static GREEN: Store<TASK_STACK_WORDS> = Store::new();
static BLUE: Store<TASK_STACK_WORDS> = Store::new();

/// main.c red_task, green_task, blue_task: toggle the LED and its probe pin, then wait.
fn blink(led: u16, probe: u16, delay_ms: u32) -> ! {
    vendor_rtos::start_tick_once();
    loop {
        siul2::toggle(led);
        siul2::toggle(probe);
        vTaskDelay(delay_ms);
    }
}
extern "C" fn red_task(_: *mut c_void) {
    blink(LED_RED, PROBE_RED, RED_DELAY_MS)
}
extern "C" fn green_task(_: *mut c_void) {
    blink(LED_GREEN, PROBE_GREEN, GREEN_DELAY_MS)
}
extern "C" fn blue_task(_: *mut c_void) {
    blink(LED_BLUE, PROBE_BLUE, BLUE_DELAY_MS)
}

/// main.c led_init: latches high (LEDs off) first, then the output buffers on.
fn led_init() {
    for p in [LED_RED, LED_GREEN, LED_BLUE, PROBE_RED, PROBE_GREEN, PROBE_BLUE] {
        siul2::set(p, true);
    }
    for p in [LED_RED, LED_GREEN, LED_BLUE, PROBE_RED, PROBE_GREEN, PROBE_BLUE] {
        siul2::mscr_modify(p, 0, siul2::OBE);
    }
}

/// main.c fatal: red LED on, the others off, interrupts off, stop.
fn fatal() -> ! {
    vendor_rt::disable_interrupts();
    siul2::set(LED_GREEN, true);
    siul2::set(LED_BLUE, true);
    siul2::set(LED_RED, false);
    loop {}
}

/// Purpose: main.c main.
/// Rationale: Same order as C: INTC, peri_clock_gating (PIT_0), system160mhz, led_init, three tasks,
///   scheduler. Interrupts stay off until the first task, as in the C FreeRTOS port.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
#[no_mangle]
extern "C" fn _start() -> ! {
    intc::init();
    vendor_rtos::set_fatal(fatal);
    vendor_rtos::tick_vector();
    mc_me::set_run_pc(0, 0x0000_0000);
    mc_me::set_run_pc(1, 0x0000_00FE);
    mc_me::gate(mc_me::pctl::PIT_0, 1);
    let _ = clock::init(clock::Pll0::MHZ160_FROM_40, board::XOSC_HZ);
    led_init();
    create(&RED, c"red", red_task, TASK_PRIORITY, core::ptr::null_mut());
    create(&GREEN, c"green", green_task, TASK_PRIORITY, core::ptr::null_mut());
    create(&BLUE, c"blue", blue_task, TASK_PRIORITY, core::ptr::null_mut());
    vTaskStartScheduler();
    fatal()
}
