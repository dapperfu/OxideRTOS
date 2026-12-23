//! OxideRTOS glue for the vendor_examples ports of NXP's FreeRTOS examples.
//!
//! What every such port needs and the C examples get from FreeRTOS and its MPC5744P port: static task
//! memory, the application hooks, and the 1 kHz tick on PIT_0 channel 0 (vector 226, priority 2).
//!
//! Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
//!
//! UNTRACED DEMO — not part of the OxideRTOS requirements baseline or qualified build.
#![no_std]

use core::cell::UnsafeCell;
use core::ffi::{c_char, c_void};
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use oxide_rtos::{configTICK_RATE_HZ, xPortSysTickHandler, xTaskCreateStatic, StackType_t, StaticTask_t, TaskHandle_t};
use oxidertos_hal::{intc, pit};

/// FreeRTOSConfig.h configPIT_CLOCK_HZ: PIT_0 counts the 40 MHz PBRIDGE clock.
pub const PIT_CLOCK_HZ: u32 = 40_000_000;
/// The FreeRTOS MPC5744P port's tick priority.
pub const TICK_PRIORITY: u8 = 2;
/// tskIDLE_PRIORITY.
pub const IDLE: u32 = 0;

/// Memory of one static task: its control block and stack.
pub struct Store<const N: usize> {
    tcb: UnsafeCell<StaticTask_t>,
    stack: UnsafeCell<[StackType_t; N]>,
}
// SAFETY: each store is handed to exactly one task before the scheduler starts.
unsafe impl<const N: usize> Sync for Store<N> {}
impl<const N: usize> Store<N> {
    pub const fn new() -> Self {
        Store { tcb: UnsafeCell::new(StaticTask_t { bytes: [0; 768] }), stack: UnsafeCell::new([0; N]) }
    }
}
impl<const N: usize> Default for Store<N> {
    fn default() -> Self {
        Self::new()
    }
}

/// The application's fatal handler, called by the malloc-failed and stack-overflow hooks.
static FATAL: AtomicUsize = AtomicUsize::new(0);

/// Set the function the kernel hooks call on a fatal error (the C example's `fatal`).
pub fn set_fatal(f: fn() -> !) {
    FATAL.store(f as usize, Ordering::Relaxed);
}

fn fatal() -> ! {
    let f = FATAL.load(Ordering::Relaxed);
    if f != 0 {
        // SAFETY: only `set_fatal` stores here, always a `fn() -> !`.
        let f: fn() -> ! = unsafe { core::mem::transmute(f) };
        f();
    }
    loop {}
}

/// xTaskCreate as the C examples call it: a task that cannot be made is fatal.
pub fn create<const N: usize>(
    s: &'static Store<N>, name: &'static core::ffi::CStr, f: extern "C" fn(*mut c_void), prio: u32, arg: *mut c_void,
) {
    // SAFETY: each store is used by this one task only.
    let h = unsafe {
        xTaskCreateStatic(Some(f), name.as_ptr(), N as u32, arg, prio, (*s.stack.get()).as_mut_ptr(), s.tcb.get())
    };
    if h.is_null() {
        fatal();
    }
}

fn pit_tick() {
    pit::clear(0);
}

/// Register the tick vector (before the scheduler starts, interrupts still off).
pub fn tick_vector() {
    intc::register(intc::src::PIT_CH0, TICK_PRIORITY, pit_tick);
}

static TICK_STARTED: AtomicBool = AtomicBool::new(false);
static TICK_HZ: AtomicU32 = AtomicU32::new(configTICK_RATE_HZ);

/// Purpose: The PIT tick rate of the port, for examples whose FreeRTOSConfig.h sets another configTICK_RATE_HZ.
/// Rationale: The kernel only counts ticks; the time of one tick is the PIT period set here. An example
///   that counts in ticks (Blink5 at 1600 Hz) then runs unchanged.
/// Constraints: Call before the scheduler starts; kernel calls that take milliseconds still assume 1 kHz.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
pub fn set_tick_hz(hz: u32) {
    TICK_HZ.store(hz, Ordering::Relaxed);
}

/// Purpose: port.c vPortSetupTimerInterrupt: PIT_0 channel 0 at the tick rate.
/// Rationale: The C FreeRTOS port starts the PIT at the end of vTaskStartScheduler, just before the first
///   task; a port calls this first thing in each task, and only the first call starts it.
pub fn start_tick_once() {
    if !TICK_STARTED.swap(true, Ordering::Relaxed) {
        pit::enable(true);
        pit::start(0, PIT_CLOCK_HZ / TICK_HZ.load(Ordering::Relaxed), true);
    }
}

/// Every external interrupt, from `oxide_external_isr` in the boot file: registered handlers run in
/// `intc::dispatch`; the tick also drives the kernel.
#[no_mangle]
extern "C" fn oxide_on_tick() {
    if intc::dispatch() == intc::src::PIT_CH0 {
        xPortSysTickHandler();
    }
}

const SYS_STACK_WORDS: usize = 512;
static IDLE_TASK: Store<SYS_STACK_WORDS> = Store::new();
static TIMER_TASK: Store<SYS_STACK_WORDS> = Store::new();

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
