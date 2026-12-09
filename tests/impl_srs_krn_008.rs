//! Host checks written from the text of SRS-KRN-008.
//!
//! @relation(SRS-KRN-008)

use oxide_rtos::{configTOTAL_HEAP_SIZE, pvPortMalloc, test_lock, vPortFree, xPortGetFreeHeapSize};

#[test]
fn a_request_no_block_can_hold_returns_null() {
    let _guard = test_lock();
    let free = xPortGetFreeHeapSize();
    assert!(pvPortMalloc(configTOTAL_HEAP_SIZE + 1).is_null());
    assert!(pvPortMalloc(usize::MAX / 2).is_null());
    assert_eq!(xPortGetFreeHeapSize(), free);
}

#[test]
fn every_successful_allocation_holds_the_requested_bytes() {
    let _guard = test_lock();
    // Each returned block is written end to end. A short block would overlap the next one.
    let sizes = [1usize, 32, 33, 1000, 4096, 20_000];
    let mut blocks = Vec::new();
    for (fill, &size) in sizes.iter().enumerate() {
        let block = pvPortMalloc(size).cast::<u8>();
        assert!(!block.is_null(), "size {size}");
        unsafe { core::ptr::write_bytes(block, fill as u8 + 1, size) };
        blocks.push((block, size, fill as u8 + 1));
    }
    for &(block, size, fill) in &blocks {
        let bytes = unsafe { core::slice::from_raw_parts(block, size) };
        assert!(bytes.iter().all(|&byte| byte == fill), "size {size}");
    }
    for (block, _, _) in blocks {
        vPortFree(block.cast());
    }
}
