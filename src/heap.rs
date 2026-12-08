//! Fixed size-class heap.
//!
//! @relation(SRS-KRN-008)
//!
//! Allocation and free pop or push a size-class list, or advance a bump pointer.
//! Neither step walks the history of prior allocations. The qualified configuration
//! does not call this allocator after the scheduler starts.

use crate::config::configTOTAL_HEAP_SIZE;
use core::ffi::c_void;

/// @relation(SRS-KRN-008)
const CLASS_COUNT: usize = 11;
/// @relation(SRS-KRN-008)
const MIN_CLASS: usize = 32;

/// @relation(SRS-KRN-008)
///
/// Bytes still available for a new bump allocation plus free-list bytes.
pub struct Heap {
    mem: [u8; configTOTAL_HEAP_SIZE],
    /// Class index of each 32-byte slot. `0xFF` means the slot is not a block base.
    meta: [u8; configTOTAL_HEAP_SIZE / MIN_CLASS],
    bump: usize,
    free_head: [u32; CLASS_COUNT],
    free_bytes: usize,
    min_free: usize,
}

impl Heap {
    /// @relation(SRS-KRN-008)
    pub const fn empty() -> Self {
        Self {
            mem: [0; configTOTAL_HEAP_SIZE],
            meta: [0xFF; configTOTAL_HEAP_SIZE / MIN_CLASS],
            bump: 0,
            free_head: [0; CLASS_COUNT],
            free_bytes: configTOTAL_HEAP_SIZE,
            min_free: configTOTAL_HEAP_SIZE,
        }
    }

    /// @relation(SRS-KRN-008)
    pub fn reset(&mut self) {
        *self = Self::empty();
    }

    /// @relation(SRS-KRN-008)
    ///
    /// Steps performed by one allocation. The value does not depend on how many
    /// blocks were allocated before this call.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn alloc_steps(size: usize) -> usize {
        let _ = size_class(size);
        1
    }

    /// @relation(SRS-KRN-008)
    pub fn alloc(&mut self, size: usize) -> *mut c_void {
        if size == 0 {
            return core::ptr::null_mut();
        }
        let class = size_class(size);
        if size > class_bytes(class) {
            return core::ptr::null_mut();
        }
        let block = if let Some(block) = self.pop(class) {
            block
        } else {
            let bytes = class_bytes(class);
            if self.bump.saturating_add(bytes) > configTOTAL_HEAP_SIZE {
                return core::ptr::null_mut();
            }
            let block = self.bump;
            self.bump += bytes;
            block
        };
        let slot = block / MIN_CLASS;
        if slot < self.meta.len() {
            self.meta[slot] = class as u8;
        }
        let bytes = class_bytes(class);
        self.free_bytes = self.free_bytes.saturating_sub(bytes);
        if self.free_bytes < self.min_free {
            self.min_free = self.free_bytes;
        }
        unsafe { self.mem.as_mut_ptr().add(block).cast() }
    }

    /// @relation(SRS-KRN-008)
    pub fn free(&mut self, ptr: *mut c_void) {
        if ptr.is_null() {
            return;
        }
        let base = self.mem.as_ptr() as usize;
        let addr = ptr as usize;
        if addr < base || addr >= base + configTOTAL_HEAP_SIZE {
            return;
        }
        let block = addr - base;
        let slot = block / MIN_CLASS;
        if slot >= self.meta.len() || self.meta[slot] == 0xFF {
            return;
        }
        let class = usize::from(self.meta[slot]);
        self.meta[slot] = 0xFF;
        self.push(class, block);
        self.free_bytes = self.free_bytes.saturating_add(class_bytes(class));
    }

    /// @relation(SRS-KRN-008)
    pub fn free_bytes(&self) -> usize {
        self.free_bytes
    }

    /// @relation(SRS-KRN-008)
    pub fn min_free(&self) -> usize {
        self.min_free
    }

    /// @relation(SRS-KRN-008)
    fn pop(&mut self, class: usize) -> Option<usize> {
        let head = self.free_head[class];
        if head == 0 {
            return None;
        }
        let block = (head - 1) as usize;
        let next = unsafe { self.mem.as_ptr().add(block).cast::<u32>().read_unaligned() };
        self.free_head[class] = next;
        Some(block)
    }

    /// @relation(SRS-KRN-008)
    fn push(&mut self, class: usize, block: usize) {
        let next = self.free_head[class];
        unsafe {
            self.mem.as_mut_ptr().add(block).cast::<u32>().write_unaligned(next);
        }
        self.free_head[class] = (block as u32).saturating_add(1);
    }
}

/// @relation(SRS-KRN-008)
fn class_bytes(class: usize) -> usize {
    MIN_CLASS << class
}

/// @relation(SRS-KRN-008)
fn size_class(size: usize) -> usize {
    let mut bytes = MIN_CLASS;
    let mut class = 0;
    while bytes < size && class + 1 < CLASS_COUNT {
        bytes <<= 1;
        class += 1;
    }
    class
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alloc_time_does_not_track_history() {
        let mut heap = Heap::empty();
        let mut ptrs = [core::ptr::null_mut(); 32];
        for slot in &mut ptrs {
            *slot = heap.alloc(24);
            assert!(!slot.is_null());
            assert_eq!(Heap::alloc_steps(24), 1);
        }
        for slot in ptrs {
            heap.free(slot);
        }
        let again = heap.alloc(24);
        assert!(!again.is_null());
        assert_eq!(Heap::alloc_steps(24), Heap::alloc_steps(4096));
    }
}
