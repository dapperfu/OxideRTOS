//! DEVKIT-MPC5744P XCP LED blink on OxideRTOS, with the Rust XCP server on CAN0.
//!
//! A 100 ms task blinks the D7 LEDs: red 0.5 Hz, blue 1 Hz, green 2 Hz (200 ms on, 300 ms off,
//! as 250 ms halves do not fit a 100 ms task). XCP calibration parameters `red`, `blue` and
//! `green` turn each LED's blinking on (non-zero, the default) or off (0, LED off).
//! Measurements `red_led`, `blue_led`, `green_led` (1 = lit) are on event `100ms`.
//!
//! XCP on CAN0, 500 kbit/s: commands on 0x7E0, responses and DAQ on 0x7E1.
//!
//! Build: `make BIN=xcp_blink`. Test: `python3 tools/xcp_blink_sil.py`.
//!
//! Reference: plans/20261223_021057_xcp-led-blink-example.md
//!
//! UNTRACED DEMO — not part of the OxideRTOS requirements baseline or qualified build.
#![no_std]
#![no_main]
#![allow(non_upper_case_globals)]

use core::cell::UnsafeCell;
use core::ffi::{c_char, c_void};
use core::panic::PanicInfo;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use oxide_rtos::{
    configTICK_RATE_HZ, vTaskDelay, vTaskStartScheduler, xPortSysTickHandler, xTaskCreateStatic,
    xTaskDelayUntil, xTaskGetTickCount, StackType_t, StaticTask_t, TaskHandle_t, TickType_t,
};
use oxidertos_hal::{board, flexcan, intc, siul2::Pin, stm};
use xcp_server::{calibration, measurement, Config, Event, FnClock, Server, Transmit, Unit, Unrestricted};

const STACK_WORDS: usize = 512;
/// The XCP task holds the server (DAQ tables and packet buffer) on its stack.
const XCP_STACK_WORDS: usize = 2048;
const TICK_CH: u8 = 0;

/// LED task period: 100 ms.
const STEP_TICKS: TickType_t = configTICK_RATE_HZ / 10;
const _: () = assert!(STEP_TICKS * 10 == configTICK_RATE_HZ, "100 ms must be a whole number of ticks");

/// XCP on CAN0: master to server, server to master, and their message buffers.
const XCP_CMD_ID: flexcan::Id = flexcan::Id::Standard(0x7E0);
const XCP_RES_ID: flexcan::Id = flexcan::Id::Standard(0x7E1);
const XCP_RX_MB: u8 = 8;
const XCP_TX_MB: u8 = 9;

static EV_100MS: Event = Event::new(c"100ms", 100, Unit::Ms1);
static EVENTS: [&Event; 1] = [&EV_100MS];

/// Red LED blinking, 0.5 Hz: 0 = off, otherwise blinking.
#[calibration]
static red: u8 = 1;
/// Blue LED blinking, 1 Hz: 0 = off, otherwise blinking.
#[calibration]
static blue: u8 = 1;
/// Green LED blinking, 2 Hz: 0 = off, otherwise blinking.
#[calibration]
static green: u8 = 1;
/// Red LED now, 1 = lit.
#[measurement(event = EV_100MS)]
static red_led: u8 = 0;
/// Blue LED now, 1 = lit.
#[measurement(event = EV_100MS)]
static blue_led: u8 = 0;
/// Green LED now, 1 = lit.
#[measurement(event = EV_100MS)]
static green_led: u8 = 0;

/// STM counts per kernel tick and per microsecond, set in `_start` from the clock `board::init` reports.
static TICK_COUNTS: AtomicU32 = AtomicU32::new(0);
static COUNTS_PER_US: AtomicU32 = AtomicU32::new(1);
/// Set by the LED task after each step; the XCP task then samples event `100ms`.
static STEP_DONE: AtomicBool = AtomicBool::new(false);

struct Store<const N: usize> {
    tcb: UnsafeCell<StaticTask_t>,
    stack: UnsafeCell<[StackType_t; N]>,
}
// SAFETY: each store is handed to exactly one task before the scheduler starts.
unsafe impl<const N: usize> Sync for Store<N> {}
const fn store<const N: usize>() -> Store<N> {
    Store { tcb: UnsafeCell::new(StaticTask_t { bytes: [0; 768] }), stack: UnsafeCell::new([0; N]) }
}
static LED_TASK: Store<STACK_WORDS> = store();
static XCP_TASK: Store<XCP_STACK_WORDS> = store();
static IDLE_TASK: Store<STACK_WORDS> = store();
static TIMER_TASK: Store<STACK_WORDS> = store();

/// Purpose: Start the 1 kHz kernel tick on STM channel 0.
/// Rationale: Armed from the first task to run, so no tick arrives before the scheduler.
fn start_tick() {
    static ARMED: AtomicBool = AtomicBool::new(false);
    if ARMED.swap(true, Ordering::Relaxed) {
        return;
    }
    stm::stop();
    stm::set_count(0);
    stm::set_compare(TICK_CH, TICK_COUNTS.load(Ordering::Relaxed));
    stm::start(0, true);
}

/// One LED's blink: its enable parameter, its measurement, its pin, on and off steps of 100 ms.
struct Blink {
    enable: &'static xcp_server::Var<u8>,
    state: &'static xcp_server::Var<u8>,
    pin: Pin,
    on: u32,
    off: u32,
}

/// Purpose: Blink each enabled LED at its rate, from the 100 ms task.
/// Rationale: Parameters are read every step, so an XCP write takes effect within 100 ms.
///   A disabled LED is held off; when enabled again its blink restarts lit.
/// Assumptions: The LEDs are active low (`board::LED_*`).
/// Reference: plans/20261223_021057_xcp-led-blink-example.md
extern "C" fn leds(_: *mut c_void) {
    start_tick();
    let blinks = [
        Blink { enable: &red, state: &red_led, pin: board::LED_RED, on: 10, off: 10 },
        Blink { enable: &blue, state: &blue_led, pin: board::LED_BLUE, on: 5, off: 5 },
        Blink { enable: &green, state: &green_led, pin: board::LED_GREEN, on: 2, off: 3 },
    ];
    let mut phase = [0u32; 3];
    let mut last = xTaskGetTickCount();
    loop {
        for (b, p) in blinks.iter().zip(phase.iter_mut()) {
            let lit = if b.enable.get() != 0 {
                let lit = *p < b.on;
                *p = (*p + 1) % (b.on + b.off);
                lit
            } else {
                *p = 0;
                false
            };
            if lit { b.pin.set_low() } else { b.pin.set_high() }
            b.state.set(lit as u8);
        }
        STEP_DONE.store(true, Ordering::Release);
        xTaskDelayUntil(&mut last, STEP_TICKS);
    }
}

/// XCP packets out on CAN0, one per frame.
struct CanTx;
impl Transmit for CanTx {
    fn send(&mut self, packet: &[u8]) {
        let frame = flexcan::Frame::new(XCP_RES_ID, packet);
        // The previous packet is on the bus for at most about 250 us at 500 kbit/s.
        for _ in 0..200_000 {
            if flexcan::FLEXCAN_0.transmit(XCP_TX_MB, &frame).is_ok() {
                return;
            }
        }
    }
}

/// Purpose: Run the XCP server: commands from CAN0 every 1 ms, event `100ms` after each LED step.
/// Rationale: The only task that touches the server, so it needs no lock. 1 ms polling keeps
///   answers well inside a master's command timeout, which a 100 ms task would not.
/// Reference: plans/20261223_021057_xcp-led-blink-example.md
extern "C" fn xcp(_: *mut c_void) {
    start_tick();
    let can = flexcan::FLEXCAN_0;
    let clock = FnClock(|| stm::now() / COUNTS_PER_US.load(Ordering::Relaxed));
    // SAFETY: demo only; the master is trusted to address this program's variables
    // (plan question 11: no seed/key, no region limits).
    let memory = unsafe { Unrestricted::new() };
    let mut server: Server<_, _, 8, 8, 2, 16, 64> =
        Server::new(Config::new("xcp_blink").events(&EVENTS), memory, clock);
    let mut tx = CanTx;
    loop {
        while let Some(f) = can.receive(XCP_RX_MB) {
            if f.id == XCP_CMD_ID && !f.rtr {
                server.command(&f.data[..f.len as usize], &mut tx);
            }
        }
        if STEP_DONE.swap(false, Ordering::Acquire) {
            server.event(0, &mut tx);
        }
        vTaskDelay(1);
    }
}

fn spawn<const N: usize>(task: &Store<N>, name: *const c_char, f: extern "C" fn(*mut c_void), prio: u32) {
    let h = unsafe {
        xTaskCreateStatic(
            Some(f),
            name,
            N as u32,
            core::ptr::null_mut(),
            prio,
            (*task.stack.get()).as_mut_ptr(),
            task.tcb.get(),
        )
    };
    if h.is_null() {
        loop {}
    }
}

fn give<const N: usize>(task: &Store<N>, tcb: *mut *mut StaticTask_t, stack: *mut *mut StackType_t, words: *mut u32) {
    unsafe {
        *tcb = task.tcb.get();
        *stack = (*task.stack.get()).as_mut_ptr();
        *words = N as u32;
    }
}

/// STM channel 0 handler: schedule the next kernel tick.
fn stm_tick() {
    stm::rearm_periodic(TICK_CH, TICK_COUNTS.load(Ordering::Relaxed));
}

/// Every external interrupt, called from `oxide_external_isr` in the boot file.
#[no_mangle]
extern "C" fn oxide_on_tick() {
    if intc::dispatch() == intc::src::STM_0_CH0 {
        xPortSysTickHandler();
    }
}

#[no_mangle]
extern "C" fn vApplicationIdleHook() {}
#[no_mangle]
extern "C" fn vApplicationTickHook() {}
#[no_mangle]
extern "C" fn vApplicationMallocFailedHook() {}
#[no_mangle]
extern "C" fn vApplicationAssertHook() {}
#[no_mangle]
extern "C" fn vApplicationStackOverflowHook(_t: TaskHandle_t, _n: *mut c_char) {}
#[no_mangle]
extern "C" fn vApplicationGetIdleTaskMemory(t: *mut *mut StaticTask_t, s: *mut *mut StackType_t, w: *mut u32) {
    give(&IDLE_TASK, t, s, w);
}
#[no_mangle]
extern "C" fn vApplicationGetTimerTaskMemory(t: *mut *mut StaticTask_t, s: *mut *mut StackType_t, w: *mut u32) {
    give(&TIMER_TASK, t, s, w);
}

/// Called by `_oxide_boot` after stack, watchdog, .bss/.data and IVPR setup.
#[no_mangle]
extern "C" fn _start() -> ! {
    // Watchdog off, peripheral clocks on, 200 MHz PLL, INTC, LEDs as outputs and off.
    let clocks = board::init();
    TICK_COUNTS.store(clocks.pbridge_hz / configTICK_RATE_HZ, Ordering::Relaxed);
    COUNTS_PER_US.store(clocks.pbridge_hz / 1_000_000, Ordering::Relaxed);
    intc::register(intc::src::STM_0_CH0, 1, stm_tick);

    let can = board::can0(flexcan::Timing::K500_40MHZ);
    can.configure_rx(XCP_RX_MB, XCP_CMD_ID, 0x7FF);
    can.configure_tx(XCP_TX_MB);

    spawn(&XCP_TASK, c"xcp".as_ptr(), xcp, 2);
    spawn(&LED_TASK, c"leds".as_ptr(), leds, 1);
    vTaskStartScheduler();
    loop {}
}

// Memory primitives for the kernel. `compiler_builtins` ships non-VLE objects,
// so these are provided here. Volatile accesses stop LLVM turning the loops back into calls.
#[no_mangle]
unsafe extern "C" fn memset(d: *mut u8, c: i32, n: usize) -> *mut u8 {
    for i in 0..n {
        d.add(i).write_volatile(c as u8);
    }
    d
}
#[no_mangle]
unsafe extern "C" fn memcpy(d: *mut u8, s: *const u8, n: usize) -> *mut u8 {
    for i in 0..n {
        d.add(i).write_volatile(s.add(i).read_volatile());
    }
    d
}
#[no_mangle]
unsafe extern "C" fn memmove(d: *mut u8, s: *const u8, n: usize) -> *mut u8 {
    if (d as usize) <= (s as usize) {
        memcpy(d, s, n)
    } else {
        let mut i = n;
        while i > 0 {
            i -= 1;
            d.add(i).write_volatile(s.add(i).read_volatile());
        }
        d
    }
}
#[no_mangle]
unsafe extern "C" fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    for i in 0..n {
        let (x, y) = (a.add(i).read_volatile(), b.add(i).read_volatile());
        if x != y {
            return x as i32 - y as i32;
        }
    }
    0
}

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {}
}
