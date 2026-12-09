//! Multicore scheduling support and AMP inter-core communication.
//!
//! @relation(SRS-MC-001)
//! @relation(SRS-MC-003)
//! @relation(SRS-MC-006)
//! @relation(LLR-MC-006-01)
//! @relation(SRS-AMP-002)
//!
//! Single-core builds keep `configNUMBER_OF_CORES == 1`. SMP and AMP services are
//! compiled in so configurations can raise the core count without inventing a second
//! kernel crate. Physical multicore evidence remains environment-dependent.
//!
//! Multicore critical-section contention bound (host model): acquisition retries at most
//! `OXIDE_MC_CRIT_MAX_SPINS` times, then returns failure. Documented for LLR-MC-006-01.

use crate::config::configNUMBER_OF_CORES;
use crate::types::{BaseType_t, UBaseType_t, pdFALSE, pdPASS, pdTRUE};
use portable_atomic::{AtomicBool, AtomicU32, Ordering};

/// Maximum spin iterations before a multicore critical section fails closed.
///
/// @relation(LLR-MC-006-01)
pub const OXIDE_MC_CRIT_MAX_SPINS: u32 = 1024;

static MC_CRIT: AtomicBool = AtomicBool::new(false);
static MC_CRIT_OWNER: AtomicU32 = AtomicU32::new(u32::MAX);

/// Maximum logical cores the portable kernel tracks.
pub const OXIDE_MAX_CORES: usize = 8;

/// Affinity mask with all configured cores permitted.
#[must_use]
pub const fn oxide_affinity_all() -> UBaseType_t {
    if configNUMBER_OF_CORES == 0 {
        0
    } else if configNUMBER_OF_CORES >= 32 {
        UBaseType_t::MAX
    } else {
        (1u32 << configNUMBER_OF_CORES) - 1
    }
}

/// Returns whether `core` is a valid logical core index for the active configuration.
#[must_use]
pub fn oxide_core_is_valid(core: UBaseType_t) -> bool {
    (core as usize) < configNUMBER_OF_CORES as usize && (core as usize) < OXIDE_MAX_CORES
}

/// Returns whether `mask` permits execution on `core`.
#[must_use]
pub fn oxide_affinity_allows(mask: UBaseType_t, core: UBaseType_t) -> bool {
    oxide_core_is_valid(core) && (mask & (1u32 << core)) != 0
}

static CURRENT_CORE: AtomicU32 = AtomicU32::new(0);
static IPI_REQUESTS: [AtomicU32; OXIDE_MAX_CORES] = [const { AtomicU32::new(0) }; OXIDE_MAX_CORES];

/// Returns the logical core identity used by the portable kernel.
///
/// @relation(SRS-MC-002)
#[no_mangle]
pub extern "C" fn oxideGetCoreId() -> UBaseType_t {
    CURRENT_CORE.load(Ordering::SeqCst)
}

/// Sets the logical core identity for host and model verification.
///
/// @relation(SRS-MC-002)
#[no_mangle]
pub extern "C" fn oxideSetCoreId(core: UBaseType_t) -> BaseType_t {
    if !oxide_core_is_valid(core) {
        return pdFALSE;
    }
    CURRENT_CORE.store(core, Ordering::SeqCst);
    pdTRUE
}

/// Requests a reschedule on a remote compatible core.
///
/// @relation(SRS-MC-005)
#[no_mangle]
pub extern "C" fn oxideRequestCoreReschedule(core: UBaseType_t) -> BaseType_t {
    if !oxide_core_is_valid(core) {
        return pdFALSE;
    }
    IPI_REQUESTS[core as usize].fetch_add(1, Ordering::SeqCst);
    pdPASS
}

/// Consumes one pending remote-reschedule request for `core`.
///
/// @relation(SRS-MC-005)
#[no_mangle]
pub extern "C" fn oxideTakeCoreReschedule(core: UBaseType_t) -> BaseType_t {
    if !oxide_core_is_valid(core) {
        return pdFALSE;
    }
    loop {
        let current = IPI_REQUESTS[core as usize].load(Ordering::SeqCst);
        if current == 0 {
            return pdFALSE;
        }
        if IPI_REQUESTS[core as usize]
            .compare_exchange(current, current - 1, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            return pdTRUE;
        }
    }
}

/// Enters the multicore critical section with a bounded spin.
///
/// @relation(SRS-MC-006)
/// @relation(LLR-MC-006-01)
#[no_mangle]
pub extern "C" fn oxideEnterMulticoreCritical() -> BaseType_t {
    let core = oxideGetCoreId();
    for _ in 0..OXIDE_MC_CRIT_MAX_SPINS {
        if MC_CRIT
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            MC_CRIT_OWNER.store(core, Ordering::SeqCst);
            return pdPASS;
        }
        core::hint::spin_loop();
    }
    pdFALSE
}

/// Leaves the multicore critical section if owned by this core.
///
/// @relation(SRS-MC-006)
#[no_mangle]
pub extern "C" fn oxideExitMulticoreCritical() -> BaseType_t {
    let core = oxideGetCoreId();
    if MC_CRIT_OWNER.load(Ordering::SeqCst) != core {
        return pdFALSE;
    }
    MC_CRIT_OWNER.store(u32::MAX, Ordering::SeqCst);
    MC_CRIT.store(false, Ordering::SeqCst);
    pdPASS
}

/// Static AMP inter-core message slot.
///
/// Layout matches `include/oxide_multicore.h`. Concurrent access uses atomic
/// operations on the `u32` fields through raw pointers.
///
/// @relation(SRS-AMP-002)
#[repr(C)]
pub struct OxideIccEndpoint {
    /// Capacity of `bytes` in octets.
    pub capacity: u32,
    /// Occupied octet count of the pending message.
    pub length: u32,
    /// Sequence number of the last accepted message.
    pub sequence: u32,
    /// Non-zero when the peer has been marked failed.
    pub peer_failed: u32,
    /// Message bytes.
    pub bytes: *mut u8,
}

fn length_atomic<'a>(endpoint: *mut OxideIccEndpoint) -> &'a AtomicU32 {
    // SAFETY: Caller provides a live endpoint; `length` is accessed only atomically.
    unsafe { AtomicU32::from_ptr(core::ptr::addr_of_mut!((*endpoint).length)) }
}

fn sequence_atomic<'a>(endpoint: *mut OxideIccEndpoint) -> &'a AtomicU32 {
    // SAFETY: Caller provides a live endpoint; `sequence` is accessed only atomically.
    unsafe { AtomicU32::from_ptr(core::ptr::addr_of_mut!((*endpoint).sequence)) }
}

fn peer_failed_atomic<'a>(endpoint: *mut OxideIccEndpoint) -> &'a AtomicU32 {
    // SAFETY: Caller provides a live endpoint; `peer_failed` is accessed only atomically.
    unsafe { AtomicU32::from_ptr(core::ptr::addr_of_mut!((*endpoint).peer_failed)) }
}

/// Initializes a statically allocated ICC endpoint.
///
/// # Safety
///
/// `bytes` must point at `capacity` writable octets owned for the endpoint lifetime.
///
/// @relation(SRS-AMP-002)
#[no_mangle]
pub unsafe extern "C" fn oxideIccInit(endpoint: *mut OxideIccEndpoint, bytes: *mut u8, capacity: u32) -> BaseType_t {
    if endpoint.is_null() || bytes.is_null() || capacity == 0 {
        return pdFALSE;
    }
    // SAFETY: Caller provides a valid endpoint and buffer of `capacity` bytes.
    unsafe {
        (*endpoint).capacity = capacity;
        (*endpoint).length = 0;
        (*endpoint).sequence = 0;
        (*endpoint).peer_failed = 0;
        (*endpoint).bytes = bytes;
    }
    pdPASS
}

/// Sends one framed message into an empty endpoint.
///
/// @relation(SRS-AMP-002)
#[no_mangle]
pub unsafe extern "C" fn oxideIccSend(endpoint: *mut OxideIccEndpoint, data: *const u8, len: u32) -> BaseType_t {
    if endpoint.is_null() || data.is_null() || len == 0 {
        return pdFALSE;
    }
    // SAFETY: Caller owns endpoint and provides `len` readable octets.
    unsafe {
        if peer_failed_atomic(endpoint).load(Ordering::SeqCst) != 0 {
            return pdFALSE;
        }
        if len > (*endpoint).capacity {
            return pdFALSE;
        }
        if length_atomic(endpoint).load(Ordering::SeqCst) != 0 {
            return pdFALSE;
        }
        core::ptr::copy_nonoverlapping(data, (*endpoint).bytes, len as usize);
        length_atomic(endpoint).store(len, Ordering::SeqCst);
        sequence_atomic(endpoint).fetch_add(1, Ordering::SeqCst);
    }
    pdPASS
}

/// Receives one framed message from a non-empty endpoint.
///
/// @relation(SRS-AMP-002)
#[no_mangle]
pub unsafe extern "C" fn oxideIccReceive(endpoint: *mut OxideIccEndpoint, data: *mut u8, max_len: u32) -> u32 {
    if endpoint.is_null() || data.is_null() || max_len == 0 {
        return 0;
    }
    // SAFETY: Caller owns endpoint and provides `max_len` writable octets.
    unsafe {
        if peer_failed_atomic(endpoint).load(Ordering::SeqCst) != 0 {
            return 0;
        }
        let len = length_atomic(endpoint).load(Ordering::SeqCst);
        if len == 0 || len > max_len {
            return 0;
        }
        core::ptr::copy_nonoverlapping((*endpoint).bytes, data, len as usize);
        length_atomic(endpoint).store(0, Ordering::SeqCst);
        len
    }
}

/// Marks the peer of an ICC endpoint as failed.
///
/// @relation(SRS-AMP-002)
#[no_mangle]
pub unsafe extern "C" fn oxideIccMarkPeerFailed(endpoint: *mut OxideIccEndpoint) -> BaseType_t {
    if endpoint.is_null() {
        return pdFALSE;
    }
    // SAFETY: Caller owns the endpoint.
    peer_failed_atomic(endpoint).store(1, Ordering::SeqCst);
    pdPASS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn affinity_all_matches_core_count() {
        assert_eq!(oxide_affinity_all() & 1, 1);
        assert!(oxide_affinity_allows(oxide_affinity_all(), 0));
    }

    #[test]
    fn icc_round_trip_and_peer_failure() {
        let mut storage = [0u8; 16];
        let mut endpoint = OxideIccEndpoint {
            capacity: 0,
            length: 0,
            sequence: 0,
            peer_failed: 0,
            bytes: core::ptr::null_mut(),
        };
        unsafe {
            assert_eq!(oxideIccInit(&mut endpoint, storage.as_mut_ptr(), 16), pdPASS);
            let msg = [1u8, 2, 3];
            assert_eq!(oxideIccSend(&mut endpoint, msg.as_ptr(), 3), pdPASS);
            let mut out = [0u8; 8];
            assert_eq!(oxideIccReceive(&mut endpoint, out.as_mut_ptr(), 8), 3);
            assert_eq!(&out[..3], &msg);
            assert_eq!(oxideIccMarkPeerFailed(&mut endpoint), pdPASS);
            assert_eq!(oxideIccSend(&mut endpoint, msg.as_ptr(), 3), pdFALSE);
        }
    }
}
