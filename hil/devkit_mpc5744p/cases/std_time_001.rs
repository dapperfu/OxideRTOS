//! HIL case STD-TIME-001: fixed-priority preemption.
//!
//! @relation(SRS-TIME-001)
//!
//! Qualifies SRS-TIME-001 on the DEVKIT-MPC5744P bench (STD-TIME-001).
//! Human-scored analyzer capture under hil/results/STD-TIME-001/.
//! Development HIL image only; not a certified-build input.

#![cfg_attr(target_arch = "powerpc", no_std)]
#![cfg_attr(target_arch = "powerpc", no_main)]

#[cfg(target_arch = "powerpc")]
#[path = "../common/board.rs"]
mod board;

#[cfg(target_arch = "powerpc")]
mod image {
    use crate::board::{
        init_hil_pins, init_intc, pin_high, pin_low, start_tick, store, Store, PIN_HIGH, PIN_LOW, PIN_STIMULUS,
        TASK_STACK_WORDS,
    };
    use core::ffi::{c_char, c_void};
    use core::panic::PanicInfo;
    use core::ptr;
    use core::sync::atomic::{AtomicPtr, Ordering};
    use oxide_rtos::{
        portMAX_DELAY, vTaskStartScheduler, xSemaphoreCreateBinaryStatic, xSemaphoreGive, xSemaphoreTake,
        xTaskCreateStatic, SemaphoreHandle_t, StaticQueue_t, TaskHandle_t,
    };

    static LOW_TASK: Store = store();
    static HIGH_TASK: Store = store();

    struct SemStore(core::cell::UnsafeCell<StaticQueue_t>);
    // SAFETY: written once before the scheduler starts; then only the kernel uses it.
    unsafe impl Sync for SemStore {}
    static SEM_STORAGE: SemStore = SemStore(core::cell::UnsafeCell::new(StaticQueue_t { bytes: [0; 768] }));
    static SEM: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

    #[panic_handler]
    fn panic(_info: &PanicInfo) -> ! {
        loop {}
    }

    fn sem() -> SemaphoreHandle_t {
        SEM.load(Ordering::Relaxed)
    }

    extern "C" fn high_task(_arg: *mut c_void) {
        start_tick();
        loop {
            pin_low(PIN_HIGH);
            let _ = xSemaphoreTake(sem(), portMAX_DELAY);
            pin_high(PIN_HIGH);
            // Hold the high pin briefly so the analyzer can see the preemption window.
            for _ in 0..2000 {
                core::hint::spin_loop();
            }
            pin_low(PIN_HIGH);
        }
    }

    extern "C" fn low_task(_arg: *mut c_void) {
        start_tick();
        loop {
            pin_high(PIN_LOW);
            // Spin so the low task is visibly running before the give.
            for _ in 0..4000 {
                core::hint::spin_loop();
            }
            pin_high(PIN_STIMULUS);
            let _ = xSemaphoreGive(sem());
            pin_low(PIN_STIMULUS);
            // After preemption and return, drop the low pin before another loop.
            pin_low(PIN_LOW);
            for _ in 0..8000 {
                core::hint::spin_loop();
            }
        }
    }

    fn spawn(task: &Store, entry: oxide_rtos::TaskFunction_t, name: *const c_char, priority: u32) {
        let handle = unsafe {
            xTaskCreateStatic(
                entry,
                name,
                TASK_STACK_WORDS,
                ptr::null_mut(),
                priority,
                (*task.stack.get()).as_mut_ptr(),
                task.tcb.get(),
            )
        };
        if handle.is_null() {
            loop {}
        }
        let _unused: TaskHandle_t = handle;
    }

    #[no_mangle]
    extern "C" fn _start() -> ! {
        init_hil_pins();
        init_intc();
        let handle = xSemaphoreCreateBinaryStatic(SEM_STORAGE.0.get());
        if handle.is_null() {
            loop {}
        }
        SEM.store(handle, Ordering::Relaxed);
        // Higher priority first so it blocks on the empty binary semaphore.
        spawn(&HIGH_TASK, Some(high_task), c"high".as_ptr(), 3);
        spawn(&LOW_TASK, Some(low_task), c"low".as_ptr(), 1);
        vTaskStartScheduler();
        loop {}
    }
}

#[cfg(not(target_arch = "powerpc"))]
fn main() {}
