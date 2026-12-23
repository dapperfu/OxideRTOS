//! Rust port of NXP's Turn_Signal_MPC5744P on oxidertos-hal and OxideRTOS (in place of FreeRTOS).
//!
//! SW1 is the turn signal stalk pushed left, SW2 right; the RGB LED is the lamps (red left, blue right,
//! green "ready" while no signal is on) and the potentiometer sets the flash rate. The state goes out
//! every 100 ms on CAN (0x140 TURN_IO, 0x141 TURN_STATUS) and as a UART line on LINFlexD_1, and is
//! readable over XCP on CAN (0x7E0/0x7E1) with events "1ms" and "10ms". The C example (main.c, io.c,
//! can.c, uart.c, xcp_port.c) is the gold standard; its qemu_test.py and SIL survey run unchanged here.
//!
//! Tasks, as main.c: xcp (idle+4), io every 1 ms (idle+3), app every 10 ms (idle+2), can every 100 ms
//! (idle+2), uart every 100 ms (idle+1).
//!
//! Reference: plans/20261223_092415_vendor-turn-signal-port.md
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
    TaskHandle_t,
};
use oxidertos_hal::{adc, board, clock, flexcan, intc, linflexd, mc_me, pit, siul2};
use vendor_rt as _;
use xcp_server::{calibration, measurement, Config, Event, FnClock, Region, Regions, Server, Transmit, Unit};

// board.h: CAN identifiers and message buffers, LED bits of io_leds.
const CAN_ID_IO: flexcan::Id = flexcan::Id::Standard(0x140);
const CAN_ID_STATUS: flexcan::Id = flexcan::Id::Standard(0x141);
const CAN_ID_XCP_CMD: flexcan::Id = flexcan::Id::Standard(0x7E0);
const CAN_ID_XCP_RES: flexcan::Id = flexcan::Id::Standard(0x7E1);
const CAN_MB_IO: u8 = 0;
const CAN_MB_STATUS: u8 = 1;
const CAN_MB_XCP_RX: u8 = 4;
const CAN_MB_XCP_TX: u8 = 8;
const CAN_MB_XCP_TX_COUNT: u8 = 8;
const CAN_TX_WAIT_TICKS: u32 = 5;
const LED_RED: u8 = 0x01;
const LED_GREEN: u8 = 0x02;
const LED_BLUE: u8 = 0x04;

// io.h: potentiometer pad and channel, result mask, debounce length.
const PE12: u16 = 4 * 16 + 12;
const ADC_CHANNEL: u8 = 6;
const ADC_MAX: u32 = 0x0FFF;
const IO_DEBOUNCE_MS: u8 = 10;
const IO_SW1: u8 = 0x01;
const IO_SW2: u8 = 0x02;

// main.c periods and limits.
const IO_PERIOD_MS: u32 = 1;
const APP_PERIOD_MS: u16 = 10;
const BUS_PERIOD_MS: u32 = 100;
const PERIOD_MIN_MS: u32 = 100;
const MODE_OFF: u8 = 0;
const MODE_LEFT: u8 = 1;
const MODE_RIGHT: u8 = 2;
const MODE_HAZARD: u8 = 3;

// uart.c: LFDIV = 80 MHz / (16 * 19200) = 260.417, written as 260 and 6.
const UART_IBR: u32 = 260;
const UART_FBR: u32 = 6;

// FreeRTOSConfig.h and port.c: PIT_0 channel 0 counts the 40 MHz PBRIDGE clock; priority 2.
const PIT_CLOCK_HZ: u32 = 40_000_000;
const TICK_PRIORITY: u8 = 2;
const IDLE: u32 = 0;

// xcp_port.c: memory the master may use (RAM read/write, flash read).
static REGIONS: [Region; 3] = [
    Region::read_write(0x4000_0000, 384 * 1024),
    Region::read_write(0x5080_0000, 64 * 1024),
    Region::read_only(0x0100_0000, 2048 * 1024),
];

static EV_1MS: Event = Event::new(c"1ms", 1, Unit::Ms1);
static EV_10MS: Event = Event::new(c"10ms", 10, Unit::Ms1);
static EVENTS: [&Event; 2] = [&EV_1MS, &EV_10MS];

// Inputs, written by the io task every millisecond.
/// SW1, debounced: 1 pressed.
#[measurement(event = EV_1MS)]
static button1: u8 = 0;
/// SW2, debounced: 1 pressed.
#[measurement(event = EV_1MS)]
static button2: u8 = 0;
/// ADC1_AN6, 0..4095.
#[measurement(event = EV_1MS)]
static potentiometer: u16 = 0;

// Turn signal, written by the app task every 10 ms.
/// 1 on: left lamp.
#[measurement(event = EV_10MS)]
static led_red: u8 = 0;
/// 1 on: ready, no signal.
#[measurement(event = EV_10MS)]
static led_green: u8 = 0;
/// 1 on: right lamp.
#[measurement(event = EV_10MS)]
static led_blue: u8 = 0;
/// 0 off, 1 left, 2 right, 3 hazard.
#[measurement(event = EV_10MS)]
static turn_mode: u8 = 0;
/// 1: the signal stops by itself.
#[measurement(event = EV_10MS)]
static lane_change: u8 = 0;
/// Flashes a lane change still makes.
#[measurement(event = EV_10MS)]
static flashes_left: u8 = 0;
/// Flashes done, wraps at 255.
#[measurement(event = EV_10MS)]
static flash_count: u8 = 0;
/// Time of one flash.
#[measurement(event = EV_10MS)]
static flash_period_ms: u16 = 0;
/// Time into this flash.
#[measurement(event = EV_10MS)]
static flash_timer_ms: u16 = 0;

// Calibration values: in RAM, the master may change them while the program runs.
/// Potentiometer at 0: 60 flashes per minute.
#[calibration]
static cal_period_slow_ms: u16 = 1000;
/// Potentiometer at 4095: 120 per minute.
#[calibration]
static cal_period_fast_ms: u16 = 500;
/// Share of the period the lamp is on.
#[calibration]
static cal_on_percent: u8 = 50;
/// Flashes after a tap.
#[calibration]
static cal_lane_change_flashes: u8 = 3;
/// A shorter press is a tap.
#[calibration]
static cal_tap_ms: u16 = 300;
/// 1: sim_buttons replaces the button pins.
#[calibration]
static sim_enable: u8 = 0;
/// Bit 0 SW1, bit 1 SW2.
#[calibration]
static sim_buttons: u8 = 0;

/// Set by the io and app tasks after their run; the xcp task then runs that event.
static IO_DONE: AtomicBool = AtomicBool::new(false);
static APP_DONE: AtomicBool = AtomicBool::new(false);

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
    clock::set_saradc_divider(5, sys_hz);
    siul2::analog(PE12);
    adc::ADC_1.calibrate();
    adc::ADC_1.scan_continuous(1 << ADC_CHANNEL, true);
}

/// io.c io_buttons_raw: bit i set while button i reads 1 (pressed).
fn io_buttons_raw() -> u8 {
    (board::SW1.is_high() as u8) | ((board::SW2.is_high() as u8) << 1)
}

/// io.c io_debounce: a button changes after IO_DEBOUNCE_MS samples in a row that differ.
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
                if self.differ[i] >= IO_DEBOUNCE_MS {
                    self.debounced ^= mask;
                    self.differ[i] = 0;
                }
            }
        }
        self.debounced
    }
}

/// Purpose: main.c io_task: every 1 ms, debounce the buttons (or take sim_buttons) and read the potentiometer.
/// Reference: plans/20261223_092415_vendor-turn-signal-port.md
extern "C" fn io_task(_: *mut c_void) {
    let mut debounce = Debounce { debounced: 0, differ: [0; 2] };
    let mut wake = xTaskGetTickCount();
    loop {
        let raw = if sim_enable.get() != 0 { sim_buttons.get() } else { io_buttons_raw() };
        let buttons = debounce.sample(raw);
        let pot = adc::ADC_1.data(ADC_CHANNEL);
        vTaskEnterCritical();
        button1.set((buttons & IO_SW1 != 0) as u8);
        button2.set((buttons & IO_SW2 != 0) as u8);
        potentiometer.set(pot);
        vTaskExitCritical();
        IO_DONE.store(true, Ordering::Release);
        xTaskDelayUntil(&mut wake, IO_PERIOD_MS * configTICK_RATE_HZ / 1000);
    }
}

/// main.c period_from_pot: from the slow period at 0 to the fast period at ADC_MAX, at least PERIOD_MIN_MS.
fn period_from_pot(pot: u16) -> u16 {
    let slow = cal_period_slow_ms.get() as u32;
    let fast = (cal_period_fast_ms.get() as u32).min(slow);
    let period = slow - ((slow - fast) * pot as u32) / ADC_MAX;
    period.max(PERIOD_MIN_MS) as u16
}

/// State of the app task that is not measured (main.c held_side, held_ms, flashes_done, last1/last2).
struct Turn {
    held_side: u8,
    held_ms: u16,
    flashes_done: u8,
    last1: u8,
    last2: u8,
}

impl Turn {
    /// main.c turn_start: switch a signal on (or off, with MODE_OFF); the lamp starts lit.
    fn start(&mut self, mode: u8) {
        turn_mode.set(mode);
        lane_change.set(0);
        self.flashes_done = 0;
        flash_timer_ms.set(0);
    }

    /// main.c side_pressed: one button went down.
    fn side_pressed(&mut self, side: u8) {
        if turn_mode.get() == MODE_HAZARD {
            return;
        }
        if turn_mode.get() == side {
            self.start(MODE_OFF);
            self.held_side = MODE_OFF;
        } else {
            self.start(side);
            self.held_side = side;
            self.held_ms = 0;
        }
    }

    /// main.c stalk: the buttons, every APP_PERIOD_MS.
    fn stalk(&mut self, sw1: u8, sw2: u8) {
        if sw1 != 0 && sw2 != 0 {
            if !(self.last1 != 0 && self.last2 != 0) {
                self.start(if turn_mode.get() == MODE_HAZARD { MODE_OFF } else { MODE_HAZARD });
                self.held_side = MODE_OFF;
            }
        } else if sw1 != 0 && self.last1 == 0 {
            self.side_pressed(MODE_LEFT);
        } else if sw2 != 0 && self.last2 == 0 {
            self.side_pressed(MODE_RIGHT);
        }

        if self.held_side != MODE_OFF {
            let down = if self.held_side == MODE_LEFT { sw1 } else { sw2 };
            if down != 0 {
                if self.held_ms < 0xFFFF - APP_PERIOD_MS {
                    self.held_ms += APP_PERIOD_MS;
                }
            } else {
                if turn_mode.get() == self.held_side && self.held_ms < cal_tap_ms.get() {
                    lane_change.set(1);
                }
                self.held_side = MODE_OFF;
            }
        }
        self.last1 = sw1;
        self.last2 = sw2;
    }

    /// main.c flasher: every APP_PERIOD_MS; true while the lamp is lit.
    fn flasher(&mut self, pot: u16) -> bool {
        let period = period_from_pot(pot);
        let percent = (cal_on_percent.get() as u32).min(100);
        let mut timer = flash_timer_ms.get();
        let wanted = cal_lane_change_flashes.get();

        flash_period_ms.set(period);
        if turn_mode.get() == MODE_OFF {
            flash_timer_ms.set(0);
            flashes_left.set(0);
            return false;
        }

        let lit = (timer as u32) < (period as u32 * percent) / 100;
        timer = timer.wrapping_add(APP_PERIOD_MS);
        if timer >= period {
            timer = 0;
            flash_count.set(flash_count.get().wrapping_add(1));
            if self.flashes_done < 0xFF {
                self.flashes_done += 1;
            }
        }
        flash_timer_ms.set(timer);

        if lane_change.get() != 0 {
            if self.flashes_done >= wanted {
                self.start(MODE_OFF);
                flashes_left.set(0);
                return false;
            }
            flashes_left.set(wanted - self.flashes_done);
        } else {
            flashes_left.set(0);
        }
        lit
    }
}

/// Purpose: main.c app_task: every 10 ms, the turn signal state machine and the LEDs.
/// Rationale: Only this task writes the turn signal values; the critical section keeps them together
///   for the tasks that send them.
/// Reference: plans/20261223_092415_vendor-turn-signal-port.md
extern "C" fn app_task(_: *mut c_void) {
    let mut turn = Turn { held_side: MODE_OFF, held_ms: 0, flashes_done: 0, last1: 0, last2: 0 };
    let mut wake = xTaskGetTickCount();
    loop {
        vTaskEnterCritical();
        let (sw1, sw2, pot) = (button1.get(), button2.get(), potentiometer.get());
        vTaskExitCritical();

        vTaskEnterCritical();
        turn.stalk(sw1, sw2);
        let lit = turn.flasher(pot);
        let mode = turn_mode.get();
        let mut color = 0u8;
        if mode == MODE_OFF {
            color = LED_GREEN;
        } else if lit {
            if mode != MODE_RIGHT {
                color |= LED_RED;
            }
            if mode != MODE_LEFT {
                color |= LED_BLUE;
            }
        }
        led_red.set((color & LED_RED != 0) as u8);
        led_green.set((color & LED_GREEN != 0) as u8);
        led_blue.set((color & LED_BLUE != 0) as u8);
        vTaskExitCritical();

        io_leds(color);
        APP_DONE.store(true, Ordering::Release);
        xTaskDelayUntil(&mut wake, APP_PERIOD_MS as u32 * configTICK_RATE_HZ / 1000);
    }
}

/// main.c snapshot_t: what the CAN messages and the UART line carry.
#[derive(Clone, Copy)]
struct Snapshot {
    button1: u8,
    button2: u8,
    led_red: u8,
    led_green: u8,
    led_blue: u8,
    potentiometer: u16,
    turn_mode: u8,
    lane_change: u8,
    flashes_left: u8,
    flash_count: u8,
    flash_period_ms: u16,
}

fn snapshot() -> Snapshot {
    vTaskEnterCritical();
    let s = Snapshot {
        button1: button1.get(),
        button2: button2.get(),
        led_red: led_red.get(),
        led_green: led_green.get(),
        led_blue: led_blue.get(),
        potentiometer: potentiometer.get(),
        turn_mode: turn_mode.get(),
        lane_change: lane_change.get(),
        flashes_left: flashes_left.get(),
        flash_count: flash_count.get(),
        flash_period_ms: flash_period_ms.get(),
    };
    vTaskExitCritical();
    s
}

/// can.c can_send_any: the first of `count` buffers with no frame waiting; after CAN_TX_WAIT_TICKS
/// ticks the first is given up and reused.
fn can_send_any(first_mb: u8, count: u8, id: flexcan::Id, data: &[u8]) {
    let can = flexcan::FLEXCAN_0;
    let frame = flexcan::Frame::new(id, data);
    let mut waited = 0;
    loop {
        for mb in first_mb..first_mb + count {
            if can.transmit(mb, &frame).is_ok() {
                return;
            }
        }
        if waited >= CAN_TX_WAIT_TICKS {
            can.configure_tx(first_mb);
            let _ = can.transmit(first_mb, &frame);
            return;
        }
        vTaskDelay(1);
        waited += 1;
    }
}

/// Purpose: main.c can_task: every 100 ms, TURN_IO (0x140) and TURN_STATUS (0x141).
/// Reference: plans/20261223_092415_vendor-turn-signal-port.md
extern "C" fn can_task(_: *mut c_void) {
    let mut wake = xTaskGetTickCount();
    loop {
        let s = snapshot();
        let io = [
            s.button1 | (s.button2 << 1) | (s.led_red << 2) | (s.led_green << 3) | (s.led_blue << 4),
            (s.potentiometer >> 8) as u8,
            s.potentiometer as u8,
        ];
        can_send_any(CAN_MB_IO, 1, CAN_ID_IO, &io);
        let status = [
            s.turn_mode | (s.lane_change << 2),
            s.flashes_left,
            (s.flash_period_ms >> 8) as u8,
            s.flash_period_ms as u8,
            s.flash_count,
        ];
        can_send_any(CAN_MB_STATUS, 1, CAN_ID_STATUS, &status);
        xTaskDelayUntil(&mut wake, BUS_PERIOD_MS * configTICK_RATE_HZ / 1000);
    }
}

/// text.c: a line of text without formatting machinery.
struct Line {
    buf: [u8; 128],
    len: usize,
}
impl Line {
    fn str(&mut self, s: &str) -> &mut Self {
        for &b in s.as_bytes() {
            self.buf[self.len] = b;
            self.len += 1;
        }
        self
    }
    fn uint(&mut self, mut v: u32) -> &mut Self {
        let mut d = [0u8; 10];
        let mut n = 0;
        loop {
            d[n] = b'0' + (v % 10) as u8;
            n += 1;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        while n > 0 {
            n -= 1;
            self.buf[self.len] = d[n];
            self.len += 1;
        }
        self
    }
}

/// Purpose: main.c uart_task: every 100 ms, one line with the values of the CAN messages.
/// Reference: plans/20261223_092415_vendor-turn-signal-port.md
extern "C" fn uart_task(_: *mut c_void) {
    const MODE_NAME: [&str; 4] = ["off", "left", "right", "hazard"];
    let uart = linflexd::LINFLEXD_1;
    let mut wake = xTaskGetTickCount();
    loop {
        let s = snapshot();
        let mut l = Line { buf: [0; 128], len: 0 };
        l.str("sw1=").uint(s.button1 as u32);
        l.str(" sw2=").uint(s.button2 as u32);
        l.str(" pot=").uint(s.potentiometer as u32);
        l.str(" red=").uint(s.led_red as u32);
        l.str(" green=").uint(s.led_green as u32);
        l.str(" blue=").uint(s.led_blue as u32);
        l.str(" mode=").str(MODE_NAME[(s.turn_mode & 3) as usize]);
        l.str(" lane=").uint(s.lane_change as u32);
        l.str(" left=").uint(s.flashes_left as u32);
        l.str(" period=").uint(s.flash_period_ms as u32);
        l.str(" count=").uint(s.flash_count as u32);
        l.str("\r\n");
        uart.write_all(&l.buf[..l.len]);
        xTaskDelayUntil(&mut wake, BUS_PERIOD_MS * configTICK_RATE_HZ / 1000);
    }
}

/// xcp_port.c xcp_can_tx: the first free XCP transmit buffer, as can_send_any.
struct CanTx;
impl Transmit for CanTx {
    fn send(&mut self, packet: &[u8]) {
        can_send_any(CAN_MB_XCP_TX, CAN_MB_XCP_TX_COUNT, CAN_ID_XCP_RES, packet);
    }
}

/// Purpose: xcp_port.c xcp_task: the XCP server on CAN0.
/// Rationale: This task owns the server, so it needs no lock. It polls MB4 every tick (the C receive
///   interrupt is not visible to the SIL) and runs the events the io and app tasks flagged.
/// Reference: plans/20261223_092415_vendor-turn-signal-port.md
extern "C" fn xcp_task(_: *mut c_void) {
    start_tick();
    // SAFETY: the regions are the device's SRAM, local data RAM and flash, as xcp_mem_ok allows.
    let memory = unsafe { Regions::new(&REGIONS) };
    let clock = FnClock(|| xTaskGetTickCount().wrapping_mul(1_000_000 / configTICK_RATE_HZ));
    let mut server: Server<_, _, 8, 8, 4, 16, 64> =
        Server::new(Config::new("Turn_Signal_MPC5744P").events(&EVENTS), memory, clock);
    let can = flexcan::FLEXCAN_0;
    let mut tx = CanTx;
    loop {
        while let Some(f) = can.receive(CAN_MB_XCP_RX) {
            if f.id == CAN_ID_XCP_CMD && !f.rtr {
                server.command(&f.data[..f.len as usize], &mut tx);
            }
        }
        if IO_DONE.swap(false, Ordering::Acquire) {
            server.event(0, &mut tx);
        }
        if APP_DONE.swap(false, Ordering::Acquire) {
            server.event(1, &mut tx);
        }
        vTaskDelay(1);
    }
}

/// Purpose: port.c vPortSetupTimerInterrupt: PIT_0 channel 0 at the tick rate, priority 2.
/// Rationale: Started by the first task to run, where the C FreeRTOS port starts it.
/// Reference: plans/20261223_092415_vendor-turn-signal-port.md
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
static IO: Store<TASK_STACK_WORDS> = store();
static APP: Store<TASK_STACK_WORDS> = store();
static CAN: Store<TASK_STACK_WORDS> = store();
static UART: Store<TASK_STACK_WORDS> = store();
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
    intc::init();
    intc::register(intc::src::PIT_CH0, TICK_PRIORITY, pit_tick);

    // peri_clock_gating: all off on RUN_PC[0]; PIT_0, FlexCAN_0, LINFlexD_1 and ADC_1 on RUN_PC[1].
    mc_me::set_run_pc(0, 0x0000_0000);
    mc_me::set_run_pc(1, 0x0000_00FE);
    mc_me::gate(mc_me::pctl::PIT_0, 1);
    mc_me::gate(mc_me::pctl::FLEXCAN_0, 1);
    mc_me::gate(mc_me::pctl::LINFLEX_1, 1);
    mc_me::gate(mc_me::pctl::ADC_1, 1);

    // system160mhz: PLL0 at 160 MHz from the 40 MHz crystal.
    let clocks = clock::init(clock::Pll0::MHZ160_FROM_40, board::XOSC_HZ);

    io_init(clocks.sys_hz);
    let uart = board::uart1(UART_IBR, UART_FBR);
    uart.write_all(b"\r\nTurn_Signal_MPC5744P: CAN 0x140 and 0x141, XCP on CAN 0x7E0/0x7E1\r\n");

    // can_init: 500 kbit/s from the oscillator; MB0, MB1 and MB8..15 transmit, MB4 receives 0x7E0.
    let can = board::can0(flexcan::Timing::NXP_K500_40MHZ);
    can.configure_tx(CAN_MB_IO);
    can.configure_tx(CAN_MB_STATUS);
    for mb in CAN_MB_XCP_TX..CAN_MB_XCP_TX + CAN_MB_XCP_TX_COUNT {
        can.configure_tx(mb);
    }
    can.configure_rx(CAN_MB_XCP_RX, CAN_ID_XCP_CMD, 0x7FF);

    start_task(&XCP, c"xcp".as_ptr(), xcp_task, IDLE + 4);
    start_task(&IO, c"io".as_ptr(), io_task, IDLE + 3);
    start_task(&APP, c"app".as_ptr(), app_task, IDLE + 2);
    start_task(&CAN, c"can".as_ptr(), can_task, IDLE + 2);
    start_task(&UART, c"uart".as_ptr(), uart_task, IDLE + 1);
    vTaskStartScheduler();
    fatal();
}
