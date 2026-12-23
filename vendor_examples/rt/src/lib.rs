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
}

/// Set MSR[EE]: external interrupts from the INTC reach `oxide_external_isr`.
pub fn enable_interrupts() {
    // SAFETY: one instruction in rt/irq.s; handlers must be registered before this.
    unsafe { rt_enable_interrupts() }
}

// Memory primitives. `compiler_builtins` ships non-VLE objects, so these are provided here.
// Volatile accesses stop LLVM turning the loops back into calls.
#[no_mangle]
unsafe extern "C" fn memset(d: *mut u8, c: i32, n: usize) -> *mut u8 {
    for i in 0..n {
        d.add(i).write_volatile(c as u8);
    }
    d
}
#[no_mangle]
unsafe extern "C" fn memcpy(d: *mut u8, s: *const u8, n: usize) -> *mut u8 {
    for i in 0..n {
        d.add(i).write_volatile(s.add(i).read_volatile());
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
