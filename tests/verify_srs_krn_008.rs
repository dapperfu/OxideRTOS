//! Host verification for SRS-KRN-008, written from the requirement text and STD-KRN-008.
//!
//! @relation(SRS-KRN-008)
//!
//! SRS-KRN-008: The OxideRTOS CSCI shall allocate and release heap memory with pvPortMalloc and vPortFree,
//! completing each call in a time that does not grow with the number of prior allocations.
//!
//! This host file checks only the allocate and release results of STD-KRN-008, with 2 and with 32 blocks
//! already outstanding. The call-time bound needs the stimulus-to-return capture on target hardware and is
//! not shown by this file.

use core::ffi::c_void;
use oxide_rtos::*;

fn pairs_with_outstanding(outstanding: usize) {
    let mut held: Vec<*mut c_void> = (0..outstanding).map(|_| pvPortMalloc(64)).collect();
    assert!(held.iter().all(|block| !block.is_null()));
    let free_with_outstanding = xPortGetFreeHeapSize();
    for _ in 0..100 {
        let block = pvPortMalloc(64);
        assert!(!block.is_null());
        assert!(xPortGetFreeHeapSize() < free_with_outstanding);
        // The block is usable memory of the requested size.
        unsafe { core::ptr::write_bytes(block.cast::<u8>(), 0x5A, 64) };
        vPortFree(block);
        assert_eq!(xPortGetFreeHeapSize(), free_with_outstanding);
    }
    for block in held.drain(..) {
        vPortFree(block);
    }
}

#[test]
fn allocate_and_free_with_two_blocks_outstanding() {
    let _guard = test_lock();
    pairs_with_outstanding(2);
}

#[test]
fn allocate_and_free_with_thirty_two_blocks_outstanding() {
    let _guard = test_lock();
    pairs_with_outstanding(32);
}

#[test]
fn an_allocation_the_heap_cannot_hold_returns_null() {
    let _guard = test_lock();
    assert!(pvPortMalloc(configTOTAL_HEAP_SIZE + 1).is_null());
    let block = pvPortMalloc(64);
    assert!(!block.is_null());
    vPortFree(block);
}

#[test]
fn freeing_null_changes_nothing() {
    let _guard = test_lock();
    let free = xPortGetFreeHeapSize();
    vPortFree(core::ptr::null_mut());
    assert_eq!(xPortGetFreeHeapSize(), free);
}
