//! DEVKIT-MPC5744P RGB demo, pure Rust (startup is `global_asm!` in this file).
//!
//! - Red LED blinks at 1 Hz  (500 ms on / 500 ms off)
//! - Blue LED blinks at 2 Hz (250 ms on / 250 ms off)
//! - Green LED brightness = ADC reading (12-bit), via software PWM at ~1.95 kHz
//!
//! Time base is the STM free-running counter at 8 MHz (16 MHz IRCOSC / 2 after
//! reset, same assumption as `examples/devkit_mpc5744p.rs`). No interrupts.
//!
//! UNTRACED DEMO — not part of the OxideRTOS requirements baseline or qualified build.
#![no_std]
#![no_main]

use core::panic::PanicInfo;
use oxidertos_hal::{adc, board, mc_me, reg::Block, siul2::Pin};

/// Potentiometer input. CHECK against the DEVKIT schematic for your board revision.
const POT_ADC: adc::Adc = adc::ADC_1;
const POT_CHANNEL: u8 = 6;

const STM: Block = Block(0xFC06_8000);
const STM_CR: usize = 0x00;
const STM_CNT: usize = 0x04;
const STM_HZ: u32 = 8_000_000;

const SWT_0: Block = Block(0xFC05_0000);

const RED_HALF: u32 = STM_HZ / 2; // 1 Hz
const BLUE_HALF: u32 = STM_HZ / 4; // 2 Hz
const PWM_BITS: u32 = 12; // matches the 12-bit ADC: duty = adc / 4096
const PWM_MASK: u32 = (1 << PWM_BITS) - 1;

// Startup. rustc's assembler has no VLE mnemonics, so the reset code is
// pre-encoded VLE words. It is position independent and reads every link-time
// address from the fixed table at the start of flash (0x01000000):
//   +0 RCHW  +4 reset vector  +8 main  +12/+16 bss  +20/+24 data  +28 data LMA
//
//   e_lis 1,0x4006 ; se_li 0,0 ; e_stwu 1,-16(1) ; e_stw 0,0(1)   stack
//   e_lis 7,0x0100 ; zero .bss ; copy .data ; e_lwz 3,8(7) ; se_mtctr 3 ; se_bctrl
core::arch::global_asm!(
    r#"
    .section .boot, "ax"
    .long 0x015A0000
    .long _reset
    .long main
    .long __bss_start
    .long __bss_end
    .long __data_start
    .long __data_end
    .long __data_load
    .globl _reset
_reset:
    .long 0x7028e006
    .short 0x4800
    .long 0x182106f0, 0x54010000, 0x70e0e100, 0x5067000c, 0x50870010
    .short 0x4805, 0x0d43
    .long 0x7a000010, 0x54a30000, 0x18638004, 0x79fffff2
    .long 0x50670014, 0x50870018, 0x50a7001c
    .short 0x0d43
    .long 0x7a000018, 0x50c50000, 0x54c30000, 0x18638004, 0x18a58004, 0x79ffffea
    .long 0x50670008
    .short 0x00b3, 0x0007
    .long 0x78000000
"#
);

fn disable_watchdog() {
    SWT_0.w32(0x10, 0xC520); // SR unlock sequence
    SWT_0.w32(0x10, 0xD928);
    SWT_0.w32(0x00, 0xFF00_010A); // CR with WEN clear
}

#[no_mangle]
extern "C" fn main() -> ! {
    disable_watchdog();

    // STM: prescale /1, enable, freeze in debug.
    STM.w32(STM_CR, 0x3);

    mc_me::enable_run_pc0_all();
    mc_me::gate_on(mc_me::pctl::ADC_0);
    mc_me::gate_on(mc_me::pctl::ADC_1);
    mc_me::apply();

    let red: Pin = board::LED_RED.into_output();
    let green: Pin = board::LED_GREEN.into_output();
    let blue: Pin = board::LED_BLUE.into_output();
    // Active low: high = off.
    red.set_high();
    green.set_high();
    blue.set_high();

    POT_ADC.init(false);
    POT_ADC.start_scan(1 << POT_CHANNEL);

    let mut duty: u32 = 0;
    let start = STM.r32(STM_CNT);
    let mut red_next = start.wrapping_add(RED_HALF);
    let mut blue_next = start.wrapping_add(BLUE_HALF);

    loop {
        let now = STM.r32(STM_CNT);

        // Deadline-based toggles; wrapping arithmetic survives counter rollover.
        if now.wrapping_sub(red_next) as i32 >= 0 {
            red.toggle();
            red_next = red_next.wrapping_add(RED_HALF);
        }
        if now.wrapping_sub(blue_next) as i32 >= 0 {
            blue.toggle();
            blue_next = blue_next.wrapping_add(BLUE_HALF);
        }

        if let Some(v) = POT_ADC.latest(POT_CHANNEL) {
            duty = v as u32;
        }
        // Software PWM: on while counter phase < ADC value.
        if (now & PWM_MASK) < duty { green.set_low() } else { green.set_high() }
    }
}

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {}
}
