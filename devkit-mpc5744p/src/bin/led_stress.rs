//! DEVKIT-MPC5744P LED stress and determinism example on OxideRTOS and oxidertos-hal.
//!
//! Each LED measures one layer of timing; `tools/led_stress_sil.py` records the
//! edges in QEMU through the SIL harness and reports their jitter:
//! - Red: highest-priority task, toggles every kernel tick (500 Hz). Tick-to-task wake jitter.
//! - Green: STM channel 1 compare interrupt above the tick, toggles every 10 us (50 kHz),
//!   no kernel call. Interrupt latency jitter, including time the kernel masks interrupts.
//! - Blue: lowest-priority task, every 10 ms a burst of 200 back-to-back toggles.
//!   Raw GPIO toggle rate; gaps in a burst show preemption.
//!
//! Build: `make BIN=led_stress`. Measure: `python3 tools/led_stress_sil.py`.
//!
//! Reference: plans/20261223_013413_led-stress-determinism.md
//!
//! UNTRACED DEMO — not part of the OxideRTOS requirements baseline or qualified build.
#![no_std]
#![no_main]

use core::cell::UnsafeCell;
use core::ffi::{c_char, c_void};
use core::panic::PanicInfo;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{
    configTICK_RATE_HZ, vTaskStartScheduler, xPortSysTickHandler, xTaskCreateStatic, xTaskDelayUntil,
    xTaskGetTickCount, StackType_t, StaticTask_t, TaskHandle_t, TickType_t,
};
use oxidertos_hal::{board, intc, stm};

const STACK_WORDS: usize = 512;
const TICK_CH: u8 = 0;
const GREEN_CH: u8 = 1;
/// Green toggles every this many microseconds, from the STM channel 1 interrupt.
const GREEN_PERIOD_US: u32 = 10;
/// Blue: toggles per burst and ticks between bursts (an even count leaves the LED as it was).
const BLUE_BURST: u32 = 200;
const BLUE_EVERY_TICKS: TickType_t = 10;

/// STM counts per kernel tick and per green toggle, set in `_start` from the clock `board::init` reports.
static TICK_COUNTS: AtomicU32 = AtomicU32::new(0);
static GREEN_COUNTS: AtomicU32 = AtomicU32::new(0);

struct Store {
    tcb: UnsafeCell<StaticTask_t>,
    stack: UnsafeCell<[StackType_t; STACK_WORDS]>,
}
// SAFETY: each store is handed to exactly one task before the scheduler starts.
unsafe impl Sync for Store {}
const fn store() -> Store {
    Store { tcb: UnsafeCell::new(StaticTask_t { bytes: [0; 768] }), stack: UnsafeCell::new([0; STACK_WORDS]) }
}
static RED_TASK: Store = store();
static BLUE_TASK: Store = store();
static IDLE_TASK: Store = store();
static TIMER_TASK: Store = store();

/// Purpose: Start the STM with the kernel tick on channel 0 and the green toggle on channel 1.
/// Rationale: Armed from the first task to run, so no tick arrives before the scheduler.
fn start_timers() {
    static ARMED: AtomicU32 = AtomicU32::new(0);
    if ARMED.swap(1, Ordering::Relaxed) != 0 {
        return;
    }
    stm::stop();
    stm::set_count(0);
    stm::set_compare(TICK_CH, TICK_COUNTS.load(Ordering::Relaxed));
    stm::set_compare(GREEN_CH, GREEN_COUNTS.load(Ordering::Relaxed));
    stm::start(0, true);
}

/// Red: toggle on every kernel tick, at the highest application priority.
extern "C" fn red(_: *mut c_void) {
    start_timers();
    let mut last = xTaskGetTickCount();
    loop {
        board::LED_RED.toggle();
        xTaskDelayUntil(&mut last, 1);
    }
}

/// Blue: bursts of back-to-back toggles at the lowest priority.
extern "C" fn blue(_: *mut c_void) {
    start_timers();
    let mut last = xTaskGetTickCount();
    loop {
        for _ in 0..BLUE_BURST {
            board::LED_BLUE.toggle();
        }
        xTaskDelayUntil(&mut last, BLUE_EVERY_TICKS);
    }
}

/// Green: STM channel 1 handler. Toggle, then schedule the next compare from the last one.
fn green_isr() {
    board::LED_GREEN.toggle();
    stm::rearm_periodic(GREEN_CH, GREEN_COUNTS.load(Ordering::Relaxed));
}

fn spawn(task: &Store, name: *const c_char, f: extern "C" fn(*mut c_void), prio: u32) {
    let h = unsafe {
        xTaskCreateStatic(
            Some(f),
            name,
            STACK_WORDS as u32,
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

fn give(task: &Store, tcb: *mut *mut StaticTask_t, stack: *mut *mut StackType_t, words: *mut u32) {
    unsafe {
        *tcb = task.tcb.get();
        *stack = (*task.stack.get()).as_mut_ptr();
        *words = STACK_WORDS as u32;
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
    GREEN_COUNTS.store(clocks.pbridge_hz / 1_000_000 * GREEN_PERIOD_US, Ordering::Relaxed);
    intc::register(intc::src::STM_0_CH0, 1, stm_tick);
    intc::register(intc::src::STM_0_CH1, 2, green_isr);

    spawn(&RED_TASK, c"red".as_ptr(), red, 3);
    spawn(&BLUE_TASK, c"blue".as_ptr(), blue, 1);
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
