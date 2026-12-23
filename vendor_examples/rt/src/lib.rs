//! Runtime glue shared by the vendor example ports: memory primitives, panic handler,
//! and turning interrupts on.
//!
//! Reference: plans/20261223_024108_vendor-examples-rust-ports.md
//!
//! UNTRACED DEMO — not part of the OxideRTOS requirements baseline or qualified build.
#![no_std]

use core::panic::PanicInfo;

extern "C" {
    fn rt_enable_interrupts();
    fn rt_disable_interrupts();
}

/// Clear MSR[EE]: no external interrupt is taken until `enable_interrupts`.
pub fn disable_interrupts() {
    // SAFETY: one instruction in rt/irq.s.
    unsafe { rt_disable_interrupts() }
}

/// Set MSR[EE]: external interrupts from the INTC reach `oxide_external_isr`.
pub fn enable_interrupts() {
    // SAFETY: one instruction in rt/irq.s; handlers must be registered before this.
    unsafe { rt_enable_interrupts() }
}

// Memory primitives. `compiler_builtins` ships non-VLE objects, so these are provided here.
// Volatile accesses stop LLVM turning the loops back into calls.
/// Purpose: memset, a word at a time when the destination is word aligned.
/// Rationale: OxideRTOS clears and copies its 110 KB kernel state on the first kernel call; with byte
///   stores that took about 5 ms longer at 160 MHz and delayed the first task of an RTOS port.
/// Reference: plans/20261223_044038_vendor-led-blink-xcp-port.md
#[no_mangle]
unsafe extern "C" fn memset(d: *mut u8, c: i32, n: usize) -> *mut u8 {
    let mut i = 0;
    if d as usize % 4 == 0 {
        let w = (c as u8 as u32) * 0x0101_0101;
        while i + 4 <= n {
            (d.add(i) as *mut u32).write_volatile(w);
            i += 4;
        }
    }
    while i < n {
        d.add(i).write_volatile(c as u8);
        i += 1;
    }
    d
}
/// Purpose: memcpy, a word at a time when both pointers are word aligned (see `memset`).
#[no_mangle]
unsafe extern "C" fn memcpy(d: *mut u8, s: *const u8, n: usize) -> *mut u8 {
    let mut i = 0;
    if (d as usize | s as usize) % 4 == 0 {
        while i + 4 <= n {
            (d.add(i) as *mut u32).write_volatile((s.add(i) as *const u32).read_volatile());
            i += 4;
        }
    }
    while i < n {
        d.add(i).write_volatile(s.add(i).read_volatile());
        i += 1;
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
