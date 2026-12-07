//! Das Blinkenlights for the DEVKIT-MPC5744P.
//!
//! @relation(SRS-RES-003)
//!
//! Three tasks blink the user RGB LED. Red is 0.5 Hz, green is 1 Hz, and blue
//! is 2 Hz: each full cycle is one on interval and one off interval of equal
//! length. A task waits with `xTaskDelayUntil`. That is the only lamp timer.
//!
//! The STM runs at `configTICK_RATE_HZ` and its interrupt calls
//! `xPortSysTickHandler`. After reset the core clock is the 16 MHz IRCOSC and
//! the peripheral bridge divides by two, so the STM counts at 8 MHz.
//!
//! The host build is an empty program so host checks still compile.

#![cfg_attr(target_arch = "powerpc", no_std)]
#![cfg_attr(target_arch = "powerpc", no_main)]

#[cfg(target_arch = "powerpc")]
mod image {
    use core::cell::UnsafeCell;
    use core::ffi::{c_char, c_void};
    use core::panic::PanicInfo;
    use core::sync::atomic::{AtomicU32, Ordering};
    use oxide_rtos::{
        configTICK_RATE_HZ, vTaskStartScheduler, xPortSysTickHandler, xTaskCreateStatic, xTaskDelayUntil,
        xTaskGetTickCount, StackType_t, StaticTask_t, TaskHandle_t, TickType_t,
    };

    const STACK_WORDS: usize = 512;
    /// GPIO output, full drive, SSS = GPIO. OBE is SIUL2 MSCR bit 6.
    const MSCR_GPIO_OUT: u32 = 0x3200_0000;
    const SIUL2: u32 = 0xFFFC_0000;
    const MSCR0: u32 = SIUL2 + 0x0240;
    const GPDO0: u32 = SIUL2 + 0x1300;
    /// Active-low user LEDs. Port C pad 0 is SIUL2 GPIO 32.
    const LED_RED: u32 = 43;
    const LED_GREEN: u32 = 44;
    const LED_BLUE: u32 = 45;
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

    /// Ticks between edges. `num/den` is the blink frequency in hertz.
    const fn half_period(num: u32, den: u32) -> TickType_t {
        (configTICK_RATE_HZ * den) / (2 * num)
    }

    const _: () = assert!(half_period(1, 2) * 1 == configTICK_RATE_HZ);
    const _: () = assert!(half_period(1, 1) * 2 == configTICK_RATE_HZ);
    const _: () = assert!(half_period(2, 1) * 4 == configTICK_RATE_HZ);
    const _: () = assert!(TICK_COUNTS == STM_HZ / configTICK_RATE_HZ);

    struct Lamp {
        pad: u32,
        half_ticks: TickType_t,
    }

    static RED: Lamp = Lamp {
        pad: LED_RED,
        half_ticks: half_period(1, 2),
    };
    static GREEN: Lamp = Lamp {
        pad: LED_GREEN,
        half_ticks: half_period(1, 1),
    };
    static BLUE: Lamp = Lamp {
        pad: LED_BLUE,
        half_ticks: half_period(2, 1),
    };

    struct Store {
        tcb: UnsafeCell<StaticTask_t>,
        stack: UnsafeCell<[StackType_t; STACK_WORDS]>,
    }

    // SAFETY: each store is handed to one static task before the scheduler starts,
    // and the kernel does not share it with another creator.
    unsafe impl Sync for Store {}

    const fn store() -> Store {
        Store {
            tcb: UnsafeCell::new(StaticTask_t { bytes: [0; 768] }),
            stack: UnsafeCell::new([0; STACK_WORDS]),
        }
    }

    static RED_TASK: Store = store();
    static GREEN_TASK: Store = store();
    static BLUE_TASK: Store = store();
    static IDLE_TASK: Store = store();
    static TIMER_TASK: Store = store();

    #[panic_handler]
    fn panic(_info: &PanicInfo) -> ! {
        loop {}
    }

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

    fn pin_off(pad: u32) {
        write32(MSCR0 + pad * 4, MSCR_GPIO_OUT);
        // Active low: 1 is dark.
        write8(GPDO0 + pad, 1);
    }

    fn toggle(pad: u32) {
        let level = read8(GPDO0 + pad) ^ 1;
        write8(GPDO0 + pad, level);
    }

    /// The STM compare matches once. Arming it before `vTaskStartScheduler`
    /// can miss that match while the idle and timer tasks are created, and the
    /// next match is then a full counter wrap. The first lamp task arms it
    /// with the compare still ahead. The timer task blocks with no timeout, so
    /// a lamp task runs before any delay needs a tick.
    fn start_tick() {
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

    extern "C" fn blink(arg: *mut c_void) {
        let lamp = unsafe { &*(arg as *const Lamp) };
        start_tick();
        let mut previous = xTaskGetTickCount();
        loop {
            toggle(lamp.pad);
            xTaskDelayUntil(&mut previous, lamp.half_ticks);
        }
    }

    fn spawn(task: &Store, name: *const c_char, lamp: &Lamp) {
        let handle = unsafe {
            xTaskCreateStatic(
                Some(blink),
                name,
                STACK_WORDS as u32,
                lamp as *const Lamp as *mut c_void,
                1,
                (*task.stack.get()).as_mut_ptr(),
                task.tcb.get(),
            )
        };
        if handle.is_null() {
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

    /// One OxideRTOS tick. The STM compare is the tick source, not a lamp timer.
    /// `oxide_external_isr` is the caller.
    #[no_mangle]
    extern "C" fn oxide_on_tick() {
        // Acknowledge before the kernel runs: a context switch turns interrupts
        // on in the next task, and the INTC priority must already be popped.
        let _vector = read32(INTC + 0x20);
        arm_stm();
        write32(INTC + 0x30, 0);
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
    extern "C" fn vApplicationStackOverflowHook(_task: TaskHandle_t, _name: *mut c_char) {}

    #[no_mangle]
    extern "C" fn vApplicationGetIdleTaskMemory(
        tcb: *mut *mut StaticTask_t,
        stack: *mut *mut StackType_t,
        words: *mut u32,
    ) {
        give(&IDLE_TASK, tcb, stack, words);
    }

    #[no_mangle]
    extern "C" fn vApplicationGetTimerTaskMemory(
        tcb: *mut *mut StaticTask_t,
        stack: *mut *mut StackType_t,
        words: *mut u32,
    ) {
        give(&TIMER_TASK, tcb, stack, words);
    }

    #[no_mangle]
    extern "C" fn _start() -> ! {
        pin_off(LED_RED);
        pin_off(LED_GREEN);
        pin_off(LED_BLUE);
        // Software vector mode. Priority 1 on STM channel 0, vector 36.
        // CPR 0 lets that priority through. External interrupts stay off until
        // the first task switch restores a task MSR with EE set.
        write32(INTC, 0);
        write16(INTC_PSR36, 0x8001);
        write32(INTC + 0x10, 0);
        spawn(&RED_TASK, c"red".as_ptr(), &RED);
        spawn(&GREEN_TASK, c"green".as_ptr(), &GREEN);
        spawn(&BLUE_TASK, c"blue".as_ptr(), &BLUE);
        vTaskStartScheduler();
        loop {}
    }
}

#[cfg(not(target_arch = "powerpc"))]
fn main() {}
