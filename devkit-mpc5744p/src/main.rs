//! DEVKIT-MPC5744P RGB demo on OxideRTOS.
//!
//! All timing comes from the OxideRTOS tick (`configTICK_RATE_HZ`, STM channel 0):
//! - Red task:   toggles every 500 ticks -> 1 Hz, waits with `xTaskDelayUntil`
//! - Blue task:  toggles every 250 ticks -> 2 Hz, waits with `xTaskDelayUntil`
//! - Green task: every tick, reads the 12-bit ADC and drives the LED with a
//!   first-order sigma-delta modulator, so average on-time = ADC / 4096.
//!
//! Reset entry, vector table and context switch are the repo's existing
//! `examples/devkit_mpc5744p_boot.s` and `src/port_e200.s`.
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
use oxidertos_hal::{adc, board, mc_me, reg::Block, siul2::Pin};

/// Potentiometer input. CHECK against the DEVKIT schematic for your board revision.
const POT_ADC: adc::Adc = adc::ADC_1;
const POT_CHANNEL: u8 = 6;
const ADC_FULL: u32 = 4096;

const STACK_WORDS: usize = 512;

const INTC: Block = Block(0xFC04_0000);
const INTC_PSR36: usize = 0xA8;
const STM: Block = Block(0xFC06_8000);
const STM_CR: usize = 0x00;
const STM_CNT: usize = 0x04;
const STM_CCR0: usize = 0x10;
const STM_CIR0: usize = 0x14;
const STM_CMP0: usize = 0x18;
/// PBRIDGE clock at reset: 16 MHz IRCOSC / 2.
const STM_HZ: u32 = 8_000_000;
const TICK_COUNTS: u32 = STM_HZ / configTICK_RATE_HZ;

/// Ticks between toggles for a blink at `hz`.
const fn half_period(hz: u32) -> TickType_t {
    configTICK_RATE_HZ / (2 * hz)
}
const _: () = assert!(half_period(1) * 2 == configTICK_RATE_HZ);
const _: () = assert!(half_period(2) * 4 == configTICK_RATE_HZ);

struct Blink {
    led: Pin,
    half_ticks: TickType_t,
}
static RED: Blink = Blink { led: board::LED_RED, half_ticks: half_period(1) };
static BLUE: Blink = Blink { led: board::LED_BLUE, half_ticks: half_period(2) };

struct Store {
    tcb: UnsafeCell<StaticTask_t>,
    stack: UnsafeCell<[StackType_t; STACK_WORDS]>,
}
// SAFETY: each store is handed to exactly one task before the scheduler starts.
unsafe impl Sync for Store {}
const fn store() -> Store {
    Store {
        tcb: UnsafeCell::new(StaticTask_t { bytes: [0; 768] }),
        stack: UnsafeCell::new([0; STACK_WORDS]),
    }
}
static RED_TASK: Store = store();
static BLUE_TASK: Store = store();
static GREEN_TASK: Store = store();
static IDLE_TASK: Store = store();
static TIMER_TASK: Store = store();

/// Arm the STM tick once, from the first task to run (see examples/devkit_mpc5744p.rs).
fn start_tick() {
    static ARMED: AtomicU32 = AtomicU32::new(0);
    if ARMED.swap(1, Ordering::Relaxed) != 0 {
        return;
    }
    STM.w32(STM_CR, 0);
    STM.w32(STM_CNT, 0);
    STM.w32(STM_CCR0, 0);
    STM.w32(STM_CIR0, 1);
    STM.w32(STM_CMP0, TICK_COUNTS);
    STM.w32(STM_CCR0, 1);
    STM.w32(STM_CR, 3);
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

extern "C" fn green(_: *mut c_void) {
    start_tick();
    let led = board::LED_GREEN;
    let mut level: u32 = 0;
    let mut acc: u32 = 0;
    let mut last = xTaskGetTickCount();
    loop {
        if let Some(v) = POT_ADC.latest(POT_CHANNEL) {
            level = v as u32;
        }
        acc += level;
        if acc >= ADC_FULL {
            acc -= ADC_FULL;
            led.set_low(); // active low: on
        } else {
            led.set_high();
        }
        xTaskDelayUntil(&mut last, 1);
    }
}

fn spawn(task: &Store, name: *const c_char, f: extern "C" fn(*mut c_void), arg: *mut c_void, prio: u32) {
    let h = unsafe {
        xTaskCreateStatic(
            Some(f),
            name,
            STACK_WORDS as u32,
            arg,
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

fn arm_stm() {
    let now = STM.r32(STM_CNT);
    let scheduled = STM.r32(STM_CMP0).wrapping_add(TICK_COUNTS);
    let next = if now.wrapping_sub(scheduled) < 0x8000_0000 { now.wrapping_add(TICK_COUNTS) } else { scheduled };
    STM.w32(STM_CMP0, next);
    STM.w32(STM_CIR0, 1);
}

/// OxideRTOS tick, called from `oxide_external_isr` in the boot file.
#[no_mangle]
extern "C" fn oxide_on_tick() {
    let _vector = INTC.r32(0x20); // IACKR
    arm_stm();
    INTC.w32(0x30, 0); // EOIR
    xPortSysTickHandler();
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
    for led in [board::LED_RED, board::LED_GREEN, board::LED_BLUE] {
        led.into_output().set_high(); // active low: off
    }

    mc_me::enable_run_pc0_all();
    mc_me::gate_on(mc_me::pctl::ADC_0);
    mc_me::gate_on(mc_me::pctl::ADC_1);
    mc_me::apply();
    POT_ADC.init(false);
    POT_ADC.start_scan(1 << POT_CHANNEL);

    // INTC software vector mode; STM ch0 (vector 36) at priority 1; CPR 0.
    INTC.w32(0x00, 0);
    INTC.w16(INTC_PSR36, 0x8001);
    INTC.w32(0x10, 0);

    spawn(&RED_TASK, c"red".as_ptr(), blink, &RED as *const Blink as *mut c_void, 1);
    spawn(&BLUE_TASK, c"blue".as_ptr(), blink, &BLUE as *const Blink as *mut c_void, 1);
    spawn(&GREEN_TASK, c"green".as_ptr(), green, core::ptr::null_mut(), 2);
    vTaskStartScheduler();
    loop {}
}

// Memory primitives for the kernel. `compiler_builtins` ships non-VLE objects,
// so these are provided here. Volatile byte accesses stop LLVM from turning the
// loops back into calls to themselves.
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
