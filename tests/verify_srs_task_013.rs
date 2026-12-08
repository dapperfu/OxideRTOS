//! Host verification for SRS-TASK-013, written from the requirement text and STD-TASK-013.
//!
//! @relation(SRS-TASK-013)
//!
//! SRS-TASK-013: The OxideRTOS CSCI shall return the current tick count from xTaskGetTickCount in Task
//! Context and from xTaskGetTickCountFromISR in Interrupt Context.
//!
//! The host tick edge is one call of the tick handler. The analyzer capture of STD-TASK-013 is replaced by
//! a count of those calls.

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};
use oxide_rtos::*;

static READS: [AtomicU32; 6] = [const { AtomicU32::new(u32::MAX) }; 6];

extern "C" fn reader(_arg: *mut c_void) {
    READS[0].store(xTaskGetTickCount(), SeqCst);
    for _ in 0..10 {
        xPortSysTickHandler();
    }
    READS[1].store(xTaskGetTickCount(), SeqCst);
    vPortSimulateInterruptEnter();
    READS[2].store(xTaskGetTickCountFromISR(), SeqCst);
    vPortSimulateInterruptExit();
    READS[3].store(xTaskGetTickCount(), SeqCst);
    vTaskDelay(7);
    READS[4].store(xTaskGetTickCount(), SeqCst);
    vPortSimulateInterruptEnter();
    READS[5].store(xTaskGetTickCountFromISR(), SeqCst);
    vPortSimulateInterruptExit();
    vTaskEndScheduler();
}

#[test]
fn task_and_interrupt_reads_follow_the_tick_edges() {
    let _guard = test_lock();
    assert_eq!(xTaskGetTickCount(), 0);
    assert_eq!(
        xTaskCreate(
            Some(reader),
            c"reader".as_ptr(),
            1024,
            core::ptr::null_mut(),
            1,
            core::ptr::null_mut()
        ),
        pdPASS
    );
    vTaskStartScheduler();
    let reads: Vec<u32> = READS.iter().map(|slot| slot.load(SeqCst)).collect();
    assert_eq!(reads[1] - reads[0], 10);
    // The interrupt read equals the task reads on either side of it.
    assert_eq!(reads[2], reads[1]);
    assert_eq!(reads[3], reads[1]);
    assert_eq!(reads[4] - reads[3], 7);
    assert_eq!(reads[5], reads[4]);
}
