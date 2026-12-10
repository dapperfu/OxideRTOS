//! Shared DEVKIT-MPC5744P HIL board support (GPIO channels, STM tick, hooks).
//!
//! @relation(SRS-TIME-001)
//!
//! Board support for the STD-TIME-001 case image, the only case that uses it.
//!
//! Development HIL only. Not part of the certified build path.

use core::cell::UnsafeCell;
use core::ffi::c_char;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{configTICK_RATE_HZ, xPortSysTickHandler, StackType_t, StaticTask_t, TaskHandle_t};

/// GPIO output, full drive, SSS = GPIO. OBE is SIUL2 MSCR bit 6.
const MSCR_GPIO_OUT: u32 = 0x3200_0000;
const SIUL2: u32 = 0xFFFC_0000;
const MSCR0: u32 = SIUL2 + 0x0240;
const GPDO0: u32 = SIUL2 + 0x1300;

/// STP CH0 — stimulus.
pub const PIN_STIMULUS: u32 = 36;
/// STP CH1 — low-priority task body.
pub const PIN_LOW: u32 = 37;
/// STP CH2 — high-priority task body.
pub const PIN_HIGH: u32 = 38;
/// STP CH3 — tick hook.
pub const PIN_TICK: u32 = 39;

const INTC: u32 = 0xFC04_0000;
const INTC_PSR36: u32 = INTC + 0xA8;
const STM: u32 = 0xFC06_8000;
const STM_CR: u32 = STM;
const STM_CNT: u32 = STM + 0x04;
const STM_CCR0: u32 = STM + 0x10;
const STM_CIR0: u32 = STM + 0x14;
const STM_CMP0: u32 = STM + 0x18;
/// PBRIDGE clock at reset: 16 MHz IRCOSC divided by 2.
const STM_HZ: u32 = 8_000_000;
const TICK_COUNTS: u32 = STM_HZ / configTICK_RATE_HZ;

const STACK_WORDS: usize = 512;

pub struct Store {
    pub tcb: UnsafeCell<StaticTask_t>,
    pub stack: UnsafeCell<[StackType_t; STACK_WORDS]>,
}

// SAFETY: each store is handed to one static task before the scheduler starts.
unsafe impl Sync for Store {}

pub const fn store() -> Store {
    Store {
        tcb: UnsafeCell::new(StaticTask_t { bytes: [0; 768] }),
        stack: UnsafeCell::new([0; STACK_WORDS]),
    }
}

pub static IDLE_TASK: Store = store();
pub static TIMER_TASK: Store = store();

fn write32(addr: u32, value: u32) {
    unsafe { (addr as *mut u32).write_volatile(value) }
}

fn read32(addr: u32) -> u32 {
    unsafe { (addr as *const u32).read_volatile() }
}

fn write16(addr: u32, value: u16) {
    unsafe { (addr as *mut u16).write_volatile(value) }
}

fn write8(addr: u32, value: u8) {
    unsafe { (addr as *mut u8).write_volatile(value) }
}

fn read8(addr: u32) -> u8 {
    unsafe { (addr as *const u8).read_volatile() }
}

/// Configure pad as GPIO output and drive low (idle for active-high HIL pins).
pub fn pin_init_low(pad: u32) {
    write32(MSCR0 + pad * 4, MSCR_GPIO_OUT);
    write8(GPDO0 + pad, 0);
}

pub fn pin_high(pad: u32) {
    write8(GPDO0 + pad, 1);
}

pub fn pin_low(pad: u32) {
    write8(GPDO0 + pad, 0);
}

pub fn pin_toggle(pad: u32) {
    write8(GPDO0 + pad, read8(GPDO0 + pad) ^ 1);
}

/// Arm STM tick once. Call from the first application task body.
pub fn start_tick() {
    static TICK_ARMED: AtomicU32 = AtomicU32::new(0);
    if TICK_ARMED.swap(1, Ordering::Relaxed) != 0 {
        return;
    }
    write32(STM_CR, 0);
    write32(STM_CNT, 0);
    write32(STM_CCR0, 0);
    write32(STM_CIR0, 1);
    write32(STM_CMP0, TICK_COUNTS);
    write32(STM_CCR0, 1);
    write32(STM_CR, 3);
}

fn arm_stm() {
    let now = read32(STM_CNT);
    let scheduled = read32(STM_CMP0).wrapping_add(TICK_COUNTS);
    let next = if now.wrapping_sub(scheduled) < 0x8000_0000 {
        now.wrapping_add(TICK_COUNTS)
    } else {
        scheduled
    };
    write32(STM_CMP0, next);
    write32(STM_CIR0, 1);
}

/// STM / external IRQ entry used by `examples/devkit_mpc5744p_boot.s`.
#[no_mangle]
pub extern "C" fn oxide_on_tick() {
    let _vector = read32(INTC + 0x20);
    arm_stm();
    write32(INTC + 0x30, 0);
    xPortSysTickHandler();
}

#[no_mangle]
pub extern "C" fn vApplicationIdleHook() {}

#[no_mangle]
pub extern "C" fn vApplicationTickHook() {
    pin_toggle(PIN_TICK);
}

#[no_mangle]
pub extern "C" fn vApplicationMallocFailedHook() {}

#[no_mangle]
pub extern "C" fn vApplicationAssertHook() {}

#[no_mangle]
pub extern "C" fn vApplicationStackOverflowHook(_task: TaskHandle_t, _name: *mut c_char) {}

fn give_store(task: &Store, tcb: *mut *mut StaticTask_t, stack: *mut *mut StackType_t, words: *mut u32) {
    unsafe {
        *tcb = task.tcb.get();
        *stack = (*task.stack.get()).as_mut_ptr();
        *words = STACK_WORDS as u32;
    }
}

#[no_mangle]
pub extern "C" fn vApplicationGetIdleTaskMemory(
    tcb: *mut *mut StaticTask_t,
    stack: *mut *mut StackType_t,
    words: *mut u32,
) {
    give_store(&IDLE_TASK, tcb, stack, words);
}

#[no_mangle]
pub extern "C" fn vApplicationGetTimerTaskMemory(
    tcb: *mut *mut StaticTask_t,
    stack: *mut *mut StackType_t,
    words: *mut u32,
) {
    give_store(&TIMER_TASK, tcb, stack, words);
}

/// INTC software-vector mode and STM priority for vector 36.
pub fn init_intc() {
    write32(INTC, 0);
    write16(INTC_PSR36, 0x8001);
    write32(INTC + 0x10, 0);
}

pub fn init_hil_pins() {
    pin_init_low(PIN_STIMULUS);
    pin_init_low(PIN_LOW);
    pin_init_low(PIN_HIGH);
    pin_init_low(PIN_TICK);
}

pub const TASK_STACK_WORDS: u32 = STACK_WORDS as u32;
