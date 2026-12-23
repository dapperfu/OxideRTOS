//! Rust port of NXP's LED_Blink_XCP_MPC5744P on oxidertos-hal and OxideRTOS (in place of FreeRTOS).
//!
//! The three colours of the RGB LED blink, each at a rate an XCP master sets (`<colour>_rate`, ticks
//! from one change to the next, 1 tick = 1 ms) and each switched by `<colour>_enabled`. The buttons
//! and the potentiometer are measurements on XCP event "10ms". XCP on CAN0 at 500 kbit/s: commands
//! 0x7E0, responses and DAQ 0x7E1. The C example (main.c, io.c, can.c, xcp_port.c) is the gold
//! standard; its qemu_test.py and SIL survey run unchanged on this image.
//!
//! Tasks, as main.c: blink every tick (priority idle+2), loop every 10 ms (idle+1), xcp (idle+3).
//!
//! Reference: plans/20261223_044038_vendor-led-blink-xcp-port.md
//!
//! UNTRACED DEMO — not part of the OxideRTOS requirements baseline or qualified build.
#![no_std]
#![no_main]
#![allow(non_upper_case_globals)]

use core::cell::UnsafeCell;
use core::ffi::{c_char, c_void};
use core::sync::atomic::{AtomicBool, Ordering};
use oxide_rtos::{
    configTICK_RATE_HZ, vTaskDelay, vTaskEnterCritical, vTaskExitCritical, vTaskStartScheduler,
    xPortSysTickHandler, xTaskCreateStatic, xTaskDelayUntil, xTaskGetTickCount, StackType_t, StaticTask_t,
    TaskHandle_t, TickType_t,
};
use oxidertos_hal::{adc, board, clock, flexcan, intc, mc_me, pit, siul2};
use vendor_rt as _;
use xcp_server::{calibration, measurement, Config, Event, FnClock, Region, Regions, Server, Transmit, Unit};

// board.h: pins, CAN identifiers and message buffers, LED bits of io_leds.
const PE12: u16 = 4 * 16 + 12;
const CAN_ID_XCP_CMD: flexcan::Id = flexcan::Id::Standard(0x7E0);
const CAN_ID_XCP_RES: flexcan::Id = flexcan::Id::Standard(0x7E1);
const CAN_MB_XCP_RX: u8 = 4;
const CAN_MB_XCP_TX: u8 = 8;
const LED_RED: u8 = 0x01;
const LED_GREEN: u8 = 0x02;
const LED_BLUE: u8 = 0x04;
const XCP_LOOP_PERIOD_MS: u32 = 10;

// io.h: ADC channel and result mask, debounce length.
const ADC_CHANNEL: u8 = 6;
const IO_DEBOUNCE_SAMPLES: u8 = 3;
const IO_SW1: u8 = 0x01;
const IO_SW2: u8 = 0x02;

// FreeRTOSConfig.h and port.c: PIT_0 channel 0 counts the 40 MHz PBRIDGE clock; vector 226, priority 2.
const PIT_CLOCK_HZ: u32 = 40_000_000;
const TICK_PRIORITY: u8 = 2;
const IDLE: u32 = 0;
const XCP_LOOP_RATE: TickType_t = XCP_LOOP_PERIOD_MS * configTICK_RATE_HZ / 1000;

// xcp_port.c: memory the master may use (RAM read/write, flash read).
const SRAM_BASE: u32 = 0x4000_0000;
const SRAM_SIZE: u32 = 384 * 1024;
const LOCAL_DMEM_BASE: u32 = 0x5080_0000;
const LOCAL_DMEM_SIZE: u32 = 64 * 1024;
const FLASH_BASE: u32 = 0x0100_0000;
const FLASH_SIZE: u32 = 2048 * 1024;
static REGIONS: [Region; 3] = [
    Region::read_write(SRAM_BASE, SRAM_SIZE),
    Region::read_write(LOCAL_DMEM_BASE, LOCAL_DMEM_SIZE),
    Region::read_only(FLASH_BASE, FLASH_SIZE),
];

static EV_LOOP: Event = Event::new(c"10ms", XCP_LOOP_PERIOD_MS as u8, Unit::Ms1);
static EVENTS: [&Event; 1] = [&EV_LOOP];

// main.c parameters: in RAM, the master may change them while the program runs.
/// Blue: ticks from one change to the next (0 is taken as 1).
#[calibration]
static blue_rate: u32 = 1000;
/// Blue: 1 blinks, 0 off.
#[calibration]
static blue_enabled: u8 = 1;
/// Green: ticks from one change to the next.
#[calibration]
static green_rate: u32 = 500;
/// Green: 1 blinks, 0 off.
#[calibration]
static green_enabled: u8 = 1;
/// Red: ticks from one change to the next.
#[calibration]
static red_rate: u32 = 250;
/// Red: 1 blinks, 0 off.
#[calibration]
static red_enabled: u8 = 1;

// main.c measurements on the event of the XCP loop.
/// SW1, debounced: 1 pressed.
#[measurement(event = EV_LOOP)]
static button1: u8 = 0;
/// SW2, debounced: 1 pressed.
#[measurement(event = EV_LOOP)]
static button2: u8 = 0;
/// ADC1_AN6, 0..4095.
#[measurement(event = EV_LOOP)]
static potentiometer: u16 = 0;
/// Blue LED: 1 on.
#[measurement(event = EV_LOOP)]
static blue_led: u8 = 0;
/// Green LED: 1 on.
#[measurement(event = EV_LOOP)]
static green_led: u8 = 0;
/// Red LED: 1 on.
#[measurement(event = EV_LOOP)]
static red_led: u8 = 0;

/// Set by the loop task after it updates the inputs; the xcp task then runs event "10ms".
static LOOP_DONE: AtomicBool = AtomicBool::new(false);

/// io.c io_leds: active low, bit set = on.
fn io_leds(color: u8) {
    siul2::set(board::LED_RED.0, color & LED_RED == 0);
    siul2::set(board::LED_GREEN.0, color & LED_GREEN == 0);
    siul2::set(board::LED_BLUE.0, color & LED_BLUE == 0);
}

/// main.c fatal: interrupts off, red LED, stop.
fn fatal() -> ! {
    vTaskEnterCritical();
    io_leds(LED_RED);
    loop {}
}

/// io.c io_init: LEDs off before their outputs are on, buttons as inputs, then the ADC.
fn io_init(sys_hz: u32) {
    for led in [board::LED_RED, board::LED_GREEN, board::LED_BLUE] {
        siul2::set(led.0, true);
    }
    for led in [board::LED_RED, board::LED_GREEN, board::LED_BLUE] {
        siul2::output(led.0, 0);
    }
    board::switches();
    // adc_init: ADC clock PLL0/5, PE12 analog, calibrate, continuous scan of channel 6.
    clock::set_saradc_divider(5, sys_hz);
    siul2::analog(PE12);
    adc::ADC_1.calibrate();
    adc::ADC_1.scan_continuous(1 << ADC_CHANNEL, true);
}

/// io.c io_buttons_raw: bit i set while button i reads 1 (pressed).
fn io_buttons_raw() -> u8 {
    (board::SW1.is_high() as u8) | ((board::SW2.is_high() as u8) << 1)
}

/// io.c io_debounce: a button changes after IO_DEBOUNCE_SAMPLES samples in a row that differ.
struct Debounce {
    debounced: u8,
    differ: [u8; 2],
}
impl Debounce {
    fn sample(&mut self, raw: u8) -> u8 {
        for i in 0..2 {
            let mask = 1u8 << i;
            if (raw ^ self.debounced) & mask == 0 {
                self.differ[i] = 0;
            } else {
                self.differ[i] += 1;
                if self.differ[i] >= IO_DEBOUNCE_SAMPLES {
                    self.debounced ^= mask;
                    self.differ[i] = 0;
                }
            }
        }
        self.debounced
    }
}

/// One colour of the RGB LED (main.c blink_t).
struct Blink {
    rate: &'static xcp_server::Var<u32>,
    enabled: &'static xcp_server::Var<u8>,
    led: &'static xcp_server::Var<u8>,
    color: u8,
    changed: TickType_t,
}

/// Purpose: main.c blink_task: every tick, switch the LEDs as their parameters say.
/// Rationale: The parameters are read every tick, so a new rate or a cleared enable acts at once.
/// Reference: plans/20261223_044038_vendor-led-blink-xcp-port.md
extern "C" fn blink_task(_: *mut c_void) {
    let mut blinks = [
        Blink { rate: &blue_rate, enabled: &blue_enabled, led: &blue_led, color: LED_BLUE, changed: 0 },
        Blink { rate: &green_rate, enabled: &green_enabled, led: &green_led, color: LED_GREEN, changed: 0 },
        Blink { rate: &red_rate, enabled: &red_enabled, led: &red_led, color: LED_RED, changed: 0 },
    ];
    let mut wake = xTaskGetTickCount();
    let mut color = 0u8;
    loop {
        let now = wake;
        for b in blinks.iter_mut() {
            let rate = b.rate.get().max(1);
            if b.enabled.get() == 0 {
                color &= !b.color;
                b.changed = now.wrapping_sub(rate); // lights when it is enabled
            } else if now.wrapping_sub(b.changed) >= rate {
                color ^= b.color;
                b.changed = now;
            }
            b.led.set((color & b.color != 0) as u8);
        }
        io_leds(color);
        xTaskDelayUntil(&mut wake, 1);
    }
}

/// Purpose: main.c xcp_loop_task: every 10 ms read the buttons and the potentiometer for XCP.
/// Rationale: The DAQ event itself runs in the xcp task, which owns the server (see `xcp_task`).
/// Reference: plans/20261223_044038_vendor-led-blink-xcp-port.md
extern "C" fn xcp_loop_task(_: *mut c_void) {
    let mut debounce = Debounce { debounced: 0, differ: [0; 2] };
    let mut wake = xTaskGetTickCount();
    loop {
        let buttons = debounce.sample(io_buttons_raw());
        let pot = adc::ADC_1.data(ADC_CHANNEL);
        // The values change together for XCP.
        vTaskEnterCritical();
        button1.set((buttons & IO_SW1 != 0) as u8);
        button2.set((buttons & IO_SW2 != 0) as u8);
        potentiometer.set(pot);
        vTaskExitCritical();
        LOOP_DONE.store(true, Ordering::Release);
        xTaskDelayUntil(&mut wake, XCP_LOOP_RATE);
    }
}

/// xcp_port.c xcp_can_tx: one frame per packet, waiting for the buffer while the one before leaves.
struct CanTx;
impl Transmit for CanTx {
    fn send(&mut self, packet: &[u8]) {
        let can = flexcan::FLEXCAN_0;
        let frame = flexcan::Frame::new(CAN_ID_XCP_RES, packet);
        let start = xTaskGetTickCount();
        while can.transmit(CAN_MB_XCP_TX, &frame).is_err() {
            if xTaskGetTickCount().wrapping_sub(start) >= 2 {
                can.configure_tx(CAN_MB_XCP_TX); // give it up, as can_send_any
            }
        }
    }
}

/// Purpose: xcp_port.c xcp_task: the XCP server on CAN0.
/// Rationale: This task owns the server, so it needs no lock (C takes a mutex because its loop task
///   calls xcp_event). It polls MB4 every tick; the C receive interrupt is not visible to the SIL.
///   Event "10ms" runs at the tick after the loop task's run, before the blink task of that tick,
///   so it samples the same values the C loop task does.
/// Reference: plans/20261223_044038_vendor-led-blink-xcp-port.md
extern "C" fn xcp_task(_: *mut c_void) {
    start_tick();
    // SAFETY: the regions are the device's SRAM, local data RAM and flash, as xcp_mem_ok allows.
    let memory = unsafe { Regions::new(&REGIONS) };
    let clock = FnClock(|| xTaskGetTickCount().wrapping_mul(1_000_000 / configTICK_RATE_HZ));
    let mut server: Server<_, _, 8, 8, 4, 16, 64> =
        Server::new(Config::new("LED_Blink_XCP_MPC5744P").events(&EVENTS), memory, clock);
    let can = flexcan::FLEXCAN_0;
    let mut tx = CanTx;
    loop {
        while let Some(f) = can.receive(CAN_MB_XCP_RX) {
            if f.id == CAN_ID_XCP_CMD && !f.rtr {
                server.command(&f.data[..f.len as usize], &mut tx);
            }
        }
        if LOOP_DONE.swap(false, Ordering::Acquire) {
            server.event(0, &mut tx);
        }
        vTaskDelay(1);
    }
}

/// Purpose: port.c vPortSetupTimerInterrupt: PIT_0 channel 0 at the tick rate, vector 226 at priority 2.
/// Rationale: Started by the first task to run, before anything else, which is where the C FreeRTOS
///   port starts it (the end of vTaskStartScheduler). Started before vTaskStartScheduler, the ticks
///   during its set-up (interrupts off) were lost and every LED change came about 20 ms later than
///   from the C image under SIL.
/// Reference: plans/20261223_044038_vendor-led-blink-xcp-port.md
fn start_tick() {
    pit::enable(true);
    pit::start(0, PIT_CLOCK_HZ / configTICK_RATE_HZ, true);
}

fn pit_tick() {
    pit::clear(0);
}

/// Every external interrupt, from `oxide_external_isr` in the boot file.
#[no_mangle]
extern "C" fn oxide_on_tick() {
    if intc::dispatch() == intc::src::PIT_CH0 {
        xPortSysTickHandler();
    }
}

struct Store<const N: usize> {
    tcb: UnsafeCell<StaticTask_t>,
    stack: UnsafeCell<[StackType_t; N]>,
}
// SAFETY: each store is handed to exactly one task before the scheduler starts.
unsafe impl<const N: usize> Sync for Store<N> {}
const fn store<const N: usize>() -> Store<N> {
    Store { tcb: UnsafeCell::new(StaticTask_t { bytes: [0; 768] }), stack: UnsafeCell::new([0; N]) }
}
/// main.c TASK_STACK_WORDS; the xcp task also holds the server (DAQ tables) on its stack.
const TASK_STACK_WORDS: usize = 512;
const XCP_STACK_WORDS: usize = 2048;
static BLINK: Store<TASK_STACK_WORDS> = store();
static LOOP: Store<TASK_STACK_WORDS> = store();
static XCP: Store<XCP_STACK_WORDS> = store();
static IDLE_TASK: Store<TASK_STACK_WORDS> = store();
static TIMER_TASK: Store<TASK_STACK_WORDS> = store();

/// main.c start_task: a task that cannot be made is fatal.
fn start_task<const N: usize>(s: &Store<N>, name: *const c_char, f: extern "C" fn(*mut c_void), prio: u32) {
    // SAFETY: each store is used by this one task only.
    let h = unsafe {
        xTaskCreateStatic(Some(f), name, N as u32, core::ptr::null_mut(), prio, (*s.stack.get()).as_mut_ptr(), s.tcb.get())
    };
    if h.is_null() {
        fatal();
    }
}

fn give<const N: usize>(s: &Store<N>, tcb: *mut *mut StaticTask_t, stack: *mut *mut StackType_t, words: *mut u32) {
    // SAFETY: the kernel passes valid out pointers once, before the scheduler starts.
    unsafe {
        *tcb = s.tcb.get();
        *stack = (*s.stack.get()).as_mut_ptr();
        *words = N as u32;
    }
}

#[no_mangle]
extern "C" fn vApplicationIdleHook() {}
#[no_mangle]
extern "C" fn vApplicationTickHook() {}
#[no_mangle]
extern "C" fn vApplicationAssertHook() {}
#[no_mangle]
extern "C" fn vApplicationMallocFailedHook() {
    fatal();
}
#[no_mangle]
extern "C" fn vApplicationStackOverflowHook(_t: TaskHandle_t, _n: *mut c_char) {
    fatal();
}
#[no_mangle]
extern "C" fn vApplicationGetIdleTaskMemory(t: *mut *mut StaticTask_t, s: *mut *mut StackType_t, w: *mut u32) {
    give(&IDLE_TASK, t, s, w);
}
#[no_mangle]
extern "C" fn vApplicationGetTimerTaskMemory(t: *mut *mut StaticTask_t, s: *mut *mut StackType_t, w: *mut u32) {
    give(&TIMER_TASK, t, s, w);
}

/// Called by `_oxide_boot` after stack, watchdog, .bss/.data and IVPR setup (main.c main).
#[no_mangle]
extern "C" fn _start() -> ! {
    // InitINTC: software vector mode; the tick vector is set here, enabled when the scheduler runs.
    intc::init();
    intc::register(intc::src::PIT_CH0, TICK_PRIORITY, pit_tick);

    // peri_clock_gating: all off on RUN_PC[0], PIT_0, FlexCAN_0 and ADC_1 on RUN_PC[1].
    mc_me::set_run_pc(0, 0x0000_0000);
    mc_me::set_run_pc(1, 0x0000_00FE);
    mc_me::gate(mc_me::pctl::PIT_0, 1);
    mc_me::gate(mc_me::pctl::FLEXCAN_0, 1);
    mc_me::gate(mc_me::pctl::ADC_1, 1);

    // system160mhz: PLL0 at 160 MHz from the 40 MHz crystal.
    let clocks = clock::init(clock::Pll0::MHZ160_FROM_40, board::XOSC_HZ);

    io_init(clocks.sys_hz);

    // can_init: 500 kbit/s from the oscillator, transmit buffer 8, MB4 receives 0x7E0.
    let can = board::can0(flexcan::Timing::NXP_K500_40MHZ);
    can.configure_tx(CAN_MB_XCP_TX);
    can.configure_rx(CAN_MB_XCP_RX, CAN_ID_XCP_CMD, 0x7FF);

    start_task(&XCP, c"xcp".as_ptr(), xcp_task, IDLE + 3);
    start_task(&BLINK, c"blink".as_ptr(), blink_task, IDLE + 2);
    start_task(&LOOP, c"loop".as_ptr(), xcp_loop_task, IDLE + 1);
    vTaskStartScheduler();
    fatal();
}
