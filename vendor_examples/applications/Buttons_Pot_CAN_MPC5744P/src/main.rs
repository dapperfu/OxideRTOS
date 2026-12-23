//! Rust port of NXP's DEVKIT-MPC5744P example Buttons_Pot_CAN_MPC5744P, on oxidertos-hal.
//!
//! The C original (DEVKIT-MPC5744P-Examples/examples/applications/Buttons_Pot_CAN_MPC5744P)
//! is the gold standard; this port does the same, in the same order:
//! - SW1 (PF12) toggles the blue LED (PC13), SW2 (PF13) the red LED (PC11), once per press;
//!   the buttons are read every 10 ms and change state when two readings agree.
//! - The potentiometer (ADC_1 channel 6, PE12) sets the green LED (PC12) brightness:
//!   duty = adc >> 4, a software PWM of 255 steps per 10 ms from PIT_0 channel 0.
//! - Every 10 ms CAN message DEVKIT_IO (0x120, DLC 4, Buttons_Pot_CAN_MPC5744P.dbc):
//!   byte 0 bit 0 SW1, bit 1 SW2, bit 2 blue on, bit 3 red on; bytes 1-2 potentiometer
//!   (MSB first); byte 3 green duty.
//! - XCP on CAN (commands 0x7E0, responses and DAQ 0x7E1), polled from the main loop, event
//!   "10ms"; measurements button1, button2, led_blue, led_red, potentiometer, led_green_duty.
//!
//! Bare metal like the original: a main loop and one interrupt (PIT_0 channel 0).
//! Build: `make`. Reference: plans/20261223_024108_vendor-examples-rust-ports.md
//!
//! UNTRACED DEMO — not part of the OxideRTOS requirements baseline or qualified build.
#![no_std]
#![no_main]
#![allow(non_upper_case_globals)]

use core::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use oxidertos_hal::{adc, board, clock, flexcan, intc, mc_me, pit, siul2};
use vendor_rt as _;
use xcp_server::{measurement, Config, Event, FnClock, Region, Regions, Server, Transmit, Unit};

// Pins (board.h). The LEDs are active low; a button pin reads 1 while pressed.
const PE12: u16 = 4 * 16 + 12;
const LED_ON: bool = false;
const LED_OFF: bool = true;

// CAN (board.h): identifiers, DLC and message buffers, one transmit buffer per sender.
const CAN_ID_DEVKIT_IO: flexcan::Id = flexcan::Id::Standard(0x120);
const CAN_DLC_DEVKIT_IO: usize = 4;
const CAN_ID_XCP_CMD: flexcan::Id = flexcan::Id::Standard(0x7E0);
const CAN_ID_XCP_RES: flexcan::Id = flexcan::Id::Standard(0x7E1);
const CAN_MB_DEVKIT_IO: u8 = 0;
const CAN_MB_XCP_TX: u8 = 1;
const CAN_MB_XCP_RX: u8 = 4;
const IO_BIT_SW1: u8 = 0x01;
const IO_BIT_SW2: u8 = 0x02;
const IO_BIT_LED_BLUE: u8 = 0x04;
const IO_BIT_LED_RED: u8 = 0x08;

// led.c: PIT_0 counts the 40 MHz PBRIDGE clock; 255 steps per 10 ms (100 Hz PWM).
const LED_DUTY_MAX: u32 = 255;
const PIT_CLOCK_HZ: u32 = 40_000_000;
const PWM_STEP_HZ: u32 = 100 * LED_DUTY_MAX;
const PWM_STEP_COUNTS: u32 = (PIT_CLOCK_HZ + PWM_STEP_HZ / 2) / PWM_STEP_HZ;
const PIT0_PRIORITY: u8 = 10;
const ADC_BITS: u32 = 12;
const ADC_CHANNEL: u8 = 6;

// xcp_port.c: a response or DAQ packet waits this many 10 ms ticks for the one before it.
const XCP_TX_WAIT_TICKS: u32 = 2;

// xcp_port.c: memory map the master may use (RAM read/write, flash read).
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

static EV_10MS: Event = Event::new(c"10ms", 10, Unit::Ms1);
static EVENTS: [&Event; 1] = [&EV_10MS];

// main.c: the latest inputs and outputs, named as the signals of the DBC file.
/// SW1: 1 pressed.
#[measurement(event = EV_10MS)]
static button1: u8 = 0;
/// SW2: 1 pressed.
#[measurement(event = EV_10MS)]
static button2: u8 = 0;
/// Blue LED: 1 on.
#[measurement(event = EV_10MS)]
static led_blue: u8 = 0;
/// Red LED: 1 on.
#[measurement(event = EV_10MS)]
static led_red: u8 = 0;
/// ADC1_AN6, 0..4095.
#[measurement(event = EV_10MS)]
static potentiometer: u16 = 0;
/// Green LED duty, 0..255.
#[measurement(event = EV_10MS)]
static led_green_duty: u8 = 0;

// led.c state: duty for the next PWM period, PWM periods so far (the 10 ms tick).
static DUTY_NEXT: AtomicU8 = AtomicU8::new(0);
static TICKS: AtomicU32 = AtomicU32::new(0);
// PIT0_isr's statics: step in the period, duty of this period. Only the ISR touches them.
static STEP: AtomicU8 = AtomicU8::new(0);
static DUTY: AtomicU8 = AtomicU8::new(0);
// can.c: frames given up because the one before had not left.
static CAN_TX_DROPPED: AtomicU32 = AtomicU32::new(0);

fn led_ticks() -> u32 {
    TICKS.load(Ordering::Relaxed)
}

/// Purpose: One step of the green LED's software PWM (led.c PIT0_isr, INTC vector 226).
/// Rationale: A new duty is taken only at step 0, so a change never cuts a period;
///   step 0 also counts the 10 ms tick of the main loop.
/// Reference: plans/20261223_024108_vendor-examples-rust-ports.md
fn pit0_isr() {
    let mut step = STEP.load(Ordering::Relaxed);
    if step == 0 {
        DUTY.store(DUTY_NEXT.load(Ordering::Relaxed), Ordering::Relaxed);
        TICKS.store(TICKS.load(Ordering::Relaxed).wrapping_add(1), Ordering::Relaxed);
    }
    let on = step < DUTY.load(Ordering::Relaxed);
    siul2::set(board::LED_GREEN.0, if on { LED_ON } else { LED_OFF });
    step += 1;
    if step as u32 >= LED_DUTY_MAX {
        step = 0;
    }
    STEP.store(step, Ordering::Relaxed);
    pit::clear(0);
}

/// Every external interrupt, from `oxide_external_isr` in the boot file.
#[no_mangle]
extern "C" fn oxide_on_tick() {
    intc::dispatch();
}

/// buttons.c: debounced SW1 and SW2.
struct Buttons {
    last: [bool; 2],
    down: [bool; 2],
    pressed: [bool; 2],
}

impl Buttons {
    const PINS: [siul2::Pin; 2] = [board::SW1, board::SW2];

    fn init() -> Self {
        board::switches();
        Buttons { last: [false; 2], down: [false; 2], pressed: [false; 2] }
    }

    /// A button changes state when two readings in a row agree; `pressed` marks the sample it went down.
    fn sample(&mut self) {
        for (i, pin) in Self::PINS.iter().enumerate() {
            let now = pin.is_high();
            self.pressed[i] = false;
            if now == self.last[i] && now != self.down[i] {
                self.down[i] = now;
                self.pressed[i] = now;
            }
            self.last[i] = now;
        }
    }
}

/// led.c led_init: LEDs off before their outputs are enabled, then the PWM interrupt and tick.
fn led_init() {
    for led in [board::LED_RED, board::LED_GREEN, board::LED_BLUE] {
        siul2::set(led.0, LED_OFF);
    }
    for led in [board::LED_RED, board::LED_GREEN, board::LED_BLUE] {
        siul2::output(led.0, 0);
    }
    pit::enable(true); // MDIS = 0, FRZ = 1
    pit::start(0, PWM_STEP_COUNTS, true);
}

/// adc.c adc_init: ADC clock PLL0/5, PE12 analog, calibrate, continuous scan of channel 6.
fn adc_init(sys_hz: u32) {
    clock::set_saradc_divider(5, sys_hz);
    siul2::analog(PE12);
    adc::ADC_1.calibrate();
    adc::ADC_1.scan_continuous(1 << ADC_CHANNEL, true);
}

/// main.c duty_from_adc: keep the top 8 of the 12 bits.
fn duty_from_adc(raw: u16) -> u8 {
    (raw >> (ADC_BITS - 8)) as u8
}

/// Purpose: can.c can_send: queue a frame on `mb`, waiting up to `wait_ticks` for the one before.
/// Rationale: A frame still pending after the wait is given up and replaced (counted in
///   CAN_TX_DROPPED); the new one is sent either way. Returns false when one was given up.
/// Reference: plans/20261223_024108_vendor-examples-rust-ports.md
fn can_send(mb: u8, id: flexcan::Id, data: &[u8], wait_ticks: u32) -> bool {
    let can = flexcan::FLEXCAN_0;
    let frame = flexcan::Frame::new(id, data);
    let start = led_ticks();
    let mut ok = true;
    loop {
        match can.transmit(mb, &frame) {
            Ok(()) => return ok,
            Err(_) if ok && led_ticks().wrapping_sub(start) >= wait_ticks => {
                can.configure_tx(mb); // give it up
                CAN_TX_DROPPED.fetch_add(1, Ordering::Relaxed);
                ok = false;
            }
            Err(_) => {}
        }
    }
}

/// xcp_port.c xcp_can_tx: responses and DAQ share one buffer, each waits for the one before.
struct XcpTx {
    failed: bool,
}
impl Transmit for XcpTx {
    fn send(&mut self, packet: &[u8]) {
        if !can_send(CAN_MB_XCP_TX, CAN_ID_XCP_RES, packet, XCP_TX_WAIT_TICKS) {
            self.failed = true;
        }
    }
}

/// Called by `_oxide_boot` after stack, watchdog, .bss/.data and IVPR setup (main.c main).
#[no_mangle]
extern "C" fn _start() -> ! {
    // xcptn_xmpl: INTC in software vector mode, PIT_0 vector at priority 10, interrupts on.
    intc::init();
    intc::register(intc::src::PIT_CH0, PIT0_PRIORITY, pit0_isr);
    vendor_rt::enable_interrupts();

    // peri_clock_gating: all off on RUN_PC[0], PIT_0, FlexCAN_0 and ADC_1 on RUN_PC[1].
    mc_me::set_run_pc(0, 0x0000_0000);
    mc_me::set_run_pc(1, 0x0000_00FE);
    mc_me::gate(mc_me::pctl::PIT_0, 1);
    mc_me::gate(mc_me::pctl::FLEXCAN_0, 1);
    mc_me::gate(mc_me::pctl::ADC_1, 1);

    // system160mhz: PLL0 at 160 MHz from the 40 MHz crystal, PBRIDGE = SYS / 4 = 40 MHz.
    let clocks = clock::init(clock::Pll0::MHZ160_FROM_40, board::XOSC_HZ);

    /* Purpose: Build the XCP server (xcp_port_init) before the PIT starts.
     * Rationale: It touches no hardware, but clearing its DAQ tables takes longer than the first
     *   39 us PWM step; built after led_init, as in C, the first tick passed before the main loop
     *   read it and every CAN frame came 10 ms late compared with the C image under SIL.
     * Reference: plans/20261223_024108_vendor-examples-rust-ports.md */
    // SAFETY: the regions are the device's SRAM, local data RAM and flash, as xcp_mem_ok allows.
    let memory = unsafe { Regions::new(&REGIONS) };
    let clock = FnClock(|| led_ticks().wrapping_mul(10_000));
    let mut xcp: Server<_, _, 8, 8, 2, 16, 64> =
        Server::new(Config::new("Buttons_Pot_CAN_MPC5744P").events(&EVENTS), memory, clock);
    let mut tx = XcpTx { failed: false };

    let mut buttons = Buttons::init();
    adc_init(clocks.sys_hz);
    led_init();

    // can_init: 500 kbit/s from the oscillator, MB0 and MB1 transmit, MB4 receives 0x7E0.
    let can = board::can0(flexcan::Timing::NXP_K500_40MHZ);
    can.configure_tx(CAN_MB_DEVKIT_IO);
    can.configure_tx(CAN_MB_XCP_TX);
    can.configure_rx(CAN_MB_XCP_RX, CAN_ID_XCP_CMD, 0x7FF);

    let mut tick = led_ticks();
    loop {
        while led_ticks() == tick {
            // xcp_port_poll: end a session whose packets nobody acknowledges, answer one command.
            if tx.failed {
                tx.failed = false;
                xcp.disconnect();
            }
            if let Some(f) = can.receive(CAN_MB_XCP_RX) {
                xcp.command(&f.data[..f.len as usize], &mut tx);
            }
        }
        tick = tick.wrapping_add(1);

        buttons.sample();
        if buttons.pressed[0] {
            board::LED_BLUE.toggle();
        }
        if buttons.pressed[1] {
            board::LED_RED.toggle();
        }
        let raw = adc::ADC_1.data(ADC_CHANNEL);
        let duty = duty_from_adc(raw);
        DUTY_NEXT.store(duty, Ordering::Relaxed);

        let mut bits = 0u8;
        if buttons.down[0] {
            bits |= IO_BIT_SW1;
        }
        if buttons.down[1] {
            bits |= IO_BIT_SW2;
        }
        if board::LED_BLUE.is_driven_high() == LED_ON {
            bits |= IO_BIT_LED_BLUE;
        }
        if board::LED_RED.is_driven_high() == LED_ON {
            bits |= IO_BIT_LED_RED;
        }
        button1.set((bits & IO_BIT_SW1 != 0) as u8);
        button2.set((bits & IO_BIT_SW2 != 0) as u8);
        led_blue.set((bits & IO_BIT_LED_BLUE != 0) as u8);
        led_red.set((bits & IO_BIT_LED_RED != 0) as u8);
        potentiometer.set(raw);
        led_green_duty.set(duty);

        let msg: [u8; CAN_DLC_DEVKIT_IO] = [bits, (raw >> 8) as u8, (raw & 0xFF) as u8, duty];
        let _ = can_send(CAN_MB_DEVKIT_IO, CAN_ID_DEVKIT_IO, &msg, 0);
        xcp.event(0, &mut tx);
    }
}

