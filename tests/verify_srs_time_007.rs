//! Host verification for SRS-TIME-007, written from the requirement text and STD-TIME-007.
//!
//! @relation(SRS-TIME-007)
//!
//! SRS-TIME-007: The OxideRTOS CSCI shall complete processing of a tick, including the transfer of every
//! task whose delay expires on that tick, in a time that does not grow with the number of delayed tasks.
//!
//! This host file checks only the transfer part: every task whose delay expires on a tick is moved out of
//! the delayed state on that tick, for 2 and for 32 delayed tasks. The time bound needs the tick-hook
//! interval on target hardware (STD-TIME-007) and is not shown by this file.

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static WOKE_AT: [AtomicU32; 32] = [const { AtomicU32::new(u32::MAX) }; 32];
static POPULATION: AtomicU32 = AtomicU32::new(0);
static EARLY: AtomicU32 = AtomicU32::new(0);

extern "C" fn sleeper(arg: *mut c_void) {
    let index = arg as usize;
    vTaskDelay(5);
    WOKE_AT[index].store(xTaskGetTickCount(), SeqCst);
    vTaskDelay(portMAX_DELAY);
}

extern "C" fn controller(_arg: *mut c_void) {
    // All sleepers block at tick 0 with a 5-tick delay, so all expire on tick 5.
    for _ in 0..4 {
        xPortSysTickHandler();
    }
    let early = (0..POPULATION.load(SeqCst) as usize)
        .filter(|&i| WOKE_AT[i].load(SeqCst) != u32::MAX)
        .count();
    EARLY.store(early as u32, SeqCst);
    // Tick 5. The sleepers have higher priority and run as soon as they are transferred.
    xPortSysTickHandler();
    vTaskEndScheduler();
}

fn run(population: usize) {
    for slot in &WOKE_AT {
        slot.store(u32::MAX, SeqCst);
    }
    POPULATION.store(population as u32, SeqCst);
    for index in 0..population {
        assert_eq!(
            xTaskCreate(
                Some(sleeper),
                c"sleeper".as_ptr(),
                256,
                index as *mut c_void,
                2,
                core::ptr::null_mut()
            ),
            pdPASS
        );
    }
    assert_eq!(
        xTaskCreate(
            Some(controller),
            c"ctl".as_ptr(),
            1024,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    assert_eq!(EARLY.load(SeqCst), 0);
    for (index, woke) in WOKE_AT.iter().enumerate().take(population) {
        assert_eq!(woke.load(SeqCst), 5, "sleeper {index} of {population}");
    }
}

#[test]
fn two_delayed_tasks_all_wake_on_their_tick() {
    let _guard = test_lock();
    run(2);
}

#[test]
fn thirty_two_delayed_tasks_all_wake_on_their_tick() {
    let _guard = test_lock();
    run(32);
}
