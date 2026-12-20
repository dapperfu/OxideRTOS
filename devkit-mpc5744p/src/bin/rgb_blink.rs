//! DEVKIT-MPC5744P RGB blink on OxideRTOS and oxidertos-hal.
//!
//! Three tasks share one body, each with its own LED and rate:
//! red 1 Hz, green 2 Hz, blue 4 Hz. Each waits with `xTaskDelayUntil`,
//! so the rates come from the kernel tick and do not drift.
//!
//! Build: `make BIN=rgb_blink`, flash: `make BIN=rgb_blink flash`.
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
use oxidertos_hal::{board, intc, siul2::Pin, stm};

const STACK_WORDS: usize = 512;
const TICK_CH: u8 = 0;
/// STM counts per kernel tick, set in `_start` from the clock `board::init` reports.
static TICK_COUNTS: AtomicU32 = AtomicU32::new(0);

/// Ticks between toggles for a blink at `hz` (two toggles per period).
const fn half_period(hz: u32) -> TickType_t {
    configTICK_RATE_HZ / (2 * hz)
}
const _: () = assert!(half_period(4) * 8 == configTICK_RATE_HZ, "tick rate must divide evenly");

struct Blink {
    led: Pin,
    half_ticks: TickType_t,
}
static RED: Blink = Blink { led: board::LED_RED, half_ticks: half_period(1) };
static GREEN: Blink = Blink { led: board::LED_GREEN, half_ticks: half_period(2) };
static BLUE: Blink = Blink { led: board::LED_BLUE, half_ticks: half_period(4) };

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
static GREEN_TASK: Store = store();
static BLUE_TASK: Store = store();
static IDLE_TASK: Store = store();
static TIMER_TASK: Store = store();

/// Arm the STM tick once, from the first task to run, so no tick arrives before the scheduler.
fn start_tick() {
    static ARMED: AtomicU32 = AtomicU32::new(0);
    if ARMED.swap(1, Ordering::Relaxed) != 0 {
        return;
    }
    stm::stop();
    stm::set_count(0);
    stm::set_compare(TICK_CH, TICK_COUNTS.load(Ordering::Relaxed));
    stm::start(0, true);
}

extern "C" fn blink(arg: *mut c_void) {
    let b = unsafe { &*(arg as *const Blink) };
    start_tick();
    let mut last = xTaskGetTickCount();
    loop {
        b.led.toggle();
        xTaskDelayUntil(&mut last, b.half_ticks);
    }
}

fn spawn(task: &Store, name: *const c_char, b: &'static Blink) {
    let h = unsafe {
        xTaskCreateStatic(
            Some(blink),
            name,
            STACK_WORDS as u32,
            b as *const Blink as *mut c_void,
            1,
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

/// STM channel 0 handler: schedule the next tick.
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
    intc::register(intc::src::STM_0_CH0, 1, stm_tick);

    spawn(&RED_TASK, c"red".as_ptr(), &RED);
    spawn(&GREEN_TASK, c"green".as_ptr(), &GREEN);
    spawn(&BLUE_TASK, c"blue".as_ptr(), &BLUE);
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
