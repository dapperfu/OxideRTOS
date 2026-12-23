//! Rust port of NXP's basics/Blink5 on oxidertos-hal and OxideRTOS.
//!
//! Five tasks blink PA8, PA7, PA6, PA5 and PA4 every 400, 200, 100, 50 and 25 ticks of a 1600 Hz tick
//! (2 to 32 Hz, a binary count); a 1 kHz task beats the red LED like a heart and dims the blue LED from
//! the potentiometer. The C example (src/main.c) is the gold standard.
//!
//! Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
//!
//! UNTRACED DEMO — not part of the OxideRTOS requirements baseline or qualified build.
#![no_std]
#![no_main]

use core::ffi::c_void;
use oxide_rtos::{vTaskStartScheduler, xTaskDelayUntil, xTaskGetTickCount, TickType_t};
use oxidertos_hal::{adc, board, clock, intc, mc_me, siul2};
use vendor_rt as _;
use vendor_rtos::{create, Store, IDLE};

/// FreeRTOSConfig.h configTICK_RATE_HZ: 1600 Hz, so 15.625 ms is a whole number of ticks.
const TICK_HZ: u32 = 1600;

const PA4: u16 = 4;
const PA5: u16 = 5;
const PA6: u16 = 6;
const PA7: u16 = 7;
const PA8: u16 = 8;
const PB6: u16 = 16 + 6;
const PE12: u16 = 4 * 16 + 12;

/// main.c leds[]: pad and ticks between changes.
const LEDS: [(u16, u32); 5] =
    [(PA8, TICK_HZ / 4), (PA7, TICK_HZ / 8), (PA6, TICK_HZ / 16), (PA5, TICK_HZ / 32), (PA4, TICK_HZ / 64)];
const LED_OFF: bool = false;
const ERROR_LED: u16 = board::LED_RED.0;
const BLUE_LED: u16 = board::LED_BLUE.0;
const ERROR_LED_ON: bool = false;
const ERROR_LED_OFF: bool = true;

const HEART_RATE_HZ: u32 = 1000;
const HEART_PERIOD_MS: u32 = 1000;
const HEART_PULSE_MS: u32 = 70;
const HEART_SECOND_MS: u32 = HEART_PERIOD_MS / 4;
const POT_CHANNEL: u8 = 6;
const POT_MAX: u32 = 4095;
const POT_PERIOD_MS: u32 = 10;

const HEART_PRIORITY: u32 = IDLE + 2;
const TASK_PRIORITY: u32 = IDLE + 1;
const TASK_STACK_WORDS: usize = 512;

static BLINK: [Store<TASK_STACK_WORDS>; 5] = [Store::new(), Store::new(), Store::new(), Store::new(), Store::new()];
static HEART: Store<TASK_STACK_WORDS> = Store::new();
const NAMES: [&core::ffi::CStr; 5] = [c"J1-12", c"J1-10", c"J1-08", c"J1-06", c"J1-04"];

/// main.c blink_task: change the LED every half period, counted from the last wake-up.
extern "C" fn blink_task(arg: *mut c_void) {
    vendor_rtos::start_tick_once();
    let (pin, half) = LEDS[arg as usize];
    let mut wake: TickType_t = xTaskGetTickCount();
    loop {
        // SAFETY: `wake` is this task's own.
        unsafe { xTaskDelayUntil(&mut wake, half) };
        siul2::toggle(pin);
    }
}

/// main.c heart_lit: Linux's heartbeat trigger, 70 ms pulses at 0 and 250 ms of each second.
fn heart_lit(ms: u32) -> bool {
    let t = ms % HEART_PERIOD_MS;
    t < HEART_PULSE_MS || (HEART_SECOND_MS..HEART_SECOND_MS + HEART_PULSE_MS).contains(&t)
}

/// main.c pot_duty: ms of each 10 ms that blue is lit, rounded.
fn pot_duty(raw: u32) -> u32 {
    (raw.min(POT_MAX) * POT_PERIOD_MS + POT_MAX / 2) / POT_MAX
}

/// Purpose: main.c heart_task, released 1000 times a second on the 1600 Hz tick.
/// Rationale: Release n is at tick ceil(n * 1.6), so waits of 1 or 2 ticks, as in C; the LEDs follow
///   the millisecond count, not the number of waits.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
extern "C" fn heart_task(_: *mut c_void) {
    vendor_rtos::start_tick_once();
    let mut wake: TickType_t = xTaskGetTickCount();
    let mut ms: u32 = 0;
    let mut frac: u32 = HEART_RATE_HZ - 1;
    let mut duty: u32 = 0;
    loop {
        let mut ticks = TICK_HZ / HEART_RATE_HZ;
        siul2::set(ERROR_LED, if heart_lit(ms) { ERROR_LED_ON } else { ERROR_LED_OFF });
        if ms % POT_PERIOD_MS == 0 {
            duty = pot_duty(adc::ADC_1.data(POT_CHANNEL) as u32);
        }
        siul2::set(BLUE_LED, if ms % POT_PERIOD_MS < duty { ERROR_LED_ON } else { ERROR_LED_OFF });
        ms = ms.wrapping_add(1);
        frac += TICK_HZ % HEART_RATE_HZ;
        if frac >= HEART_RATE_HZ {
            frac -= HEART_RATE_HZ;
            ticks += 1;
        }
        if ticks != 0 {
            // SAFETY: `wake` is this task's own.
            unsafe { xTaskDelayUntil(&mut wake, ticks) };
        }
    }
}

/// main.c gpio_output: level first, then GPIO function, full drive and output buffer.
fn gpio_output(pin: u16, level: bool) {
    siul2::set(pin, level);
    siul2::mscr_modify(pin, 0xF, 0);
    siul2::mscr_modify(pin, siul2::SRC_FULL, siul2::SRC_FULL);
    siul2::mscr_modify(pin, 0, siul2::OBE);
}

fn pin_init() {
    for (pin, _) in LEDS {
        gpio_output(pin, LED_OFF);
    }
    gpio_output(PB6, false);
    gpio_output(ERROR_LED, ERROR_LED_OFF);
    gpio_output(BLUE_LED, ERROR_LED_OFF);
}

/// main.c pot_init: ADC_1 at PLL0/5, PE12 analog, calibrate, then convert channel 6 continuously.
fn pot_init(sys_hz: u32) {
    clock::set_saradc_divider(5, sys_hz);
    siul2::analog(PE12);
    adc::ADC_1.calibrate();
    adc::ADC_1.scan_continuous(1 << POT_CHANNEL, true);
}

/// main.c fatal: J1 LEDs and blue off, red on, interrupts off, stop.
fn fatal() -> ! {
    vendor_rt::disable_interrupts();
    for (pin, _) in LEDS {
        siul2::set(pin, LED_OFF);
    }
    siul2::set(BLUE_LED, ERROR_LED_OFF);
    siul2::set(ERROR_LED, ERROR_LED_ON);
    loop {}
}

/// Purpose: main.c main.
/// Rationale: Same order as C: INTC, peri_clock_gating (PIT_0, ADC_1), system160mhz, pins, pot, the
///   five blink tasks, the heart task, scheduler.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
#[no_mangle]
extern "C" fn _start() -> ! {
    intc::init();
    vendor_rtos::set_fatal(fatal);
    vendor_rtos::set_tick_hz(TICK_HZ);
    vendor_rtos::tick_vector();
    mc_me::set_run_pc(0, 0x0000_0000);
    mc_me::set_run_pc(1, 0x0000_00FE);
    mc_me::gate(mc_me::pctl::PIT_0, 1);
    mc_me::gate(mc_me::pctl::ADC_1, 1);
    let clocks = clock::init(clock::Pll0::MHZ160_FROM_40, board::XOSC_HZ);
    pin_init();
    pot_init(clocks.sys_hz);
    for (i, s) in BLINK.iter().enumerate() {
        create(s, NAMES[i], blink_task, TASK_PRIORITY, i as *mut c_void);
    }
    create(&HEART, c"heart", heart_task, HEART_PRIORITY, core::ptr::null_mut());
    vTaskStartScheduler();
    fatal()
}
