//! Host checks written from the text of SRS-EVT-005.
//!
//! @relation(SRS-EVT-005)

use oxide_rtos::config::event_application_bits;
use oxide_rtos::{configUSE_16_BIT_TICKS, test_lock, xEventGroupClearBits, xEventGroupCreate, xEventGroupSetBits};

#[test]
fn widths_are_8_bits_with_a_16_bit_tick_and_24_bits_otherwise() {
    assert_eq!(event_application_bits(true), 0x0000_00FF);
    assert_eq!(event_application_bits(false), 0x00FF_FFFF);
    assert_eq!(event_application_bits(true).count_ones(), 8);
    assert_eq!(event_application_bits(false).count_ones(), 24);
}

#[test]
fn qualified_image_accepts_bit_23_and_not_bit_24() {
    let _guard = test_lock();
    assert_eq!(configUSE_16_BIT_TICKS, 0);
    let group = xEventGroupCreate();
    assert!(!group.is_null());
    assert_eq!(xEventGroupSetBits(group, 1 << 23) & (1 << 23), 1 << 23);
    assert_eq!(xEventGroupSetBits(group, 1 << 24) & (1 << 24), 0);
    assert_eq!(xEventGroupSetBits(group, 0xFF00_0000) & 0xFF00_0000, 0);
    // xEventGroupClearBits returns the bits before the clear. No kernel bit is reported.
    assert_eq!(xEventGroupClearBits(group, 0x00FF_FFFF), 1 << 23);
}
