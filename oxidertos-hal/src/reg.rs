//! Volatile register helpers.
use core::ptr::{read_volatile, write_volatile};

#[derive(Clone, Copy)]
pub struct Block(pub usize);

impl Block {
    #[inline] pub fn r32(self, off: usize) -> u32 { unsafe { read_volatile((self.0 + off) as *const u32) } }
    #[inline] pub fn w32(self, off: usize, v: u32) { unsafe { write_volatile((self.0 + off) as *mut u32, v) } }
    #[inline] pub fn r16(self, off: usize) -> u16 { unsafe { read_volatile((self.0 + off) as *const u16) } }
    #[inline] pub fn w16(self, off: usize, v: u16) { unsafe { write_volatile((self.0 + off) as *mut u16, v) } }
    #[inline] pub fn r8(self, off: usize) -> u8 { unsafe { read_volatile((self.0 + off) as *const u8) } }
    #[inline] pub fn w8(self, off: usize, v: u8) { unsafe { write_volatile((self.0 + off) as *mut u8, v) } }
    #[inline] pub fn m32(self, off: usize, clr: u32, set: u32) { self.w32(off, (self.r32(off) & !clr) | set) }
    #[inline] pub fn m16(self, off: usize, clr: u16, set: u16) { self.w16(off, (self.r16(off) & !clr) | set) }
}
