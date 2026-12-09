//! Cortex-M PMSAv7 MPU backend for the Cortex-M4F (and M7) port.
//!
//! @relation(SRS-PROT-002)

use portable_atomic::{AtomicBool, Ordering};

use super::{cortex_m_validate, ProtError, ProtResult, Region};

/// Maximum programmable regions for the baseline Cortex-M4F MPU model.
pub const MAX_REGIONS: usize = 8;

const MPU_TYPE: *mut u32 = 0xE000_ED90 as *mut u32;
const MPU_CTRL: *mut u32 = 0xE000_ED94 as *mut u32;
const MPU_RNR: *mut u32 = 0xE000_ED98 as *mut u32;
const MPU_RBAR: *mut u32 = 0xE000_ED9C as *mut u32;
const MPU_RASR: *mut u32 = 0xE000_EDA0 as *mut u32;

const MPU_CTRL_ENABLE: u32 = 1;
const MPU_CTRL_PRIVDEFENA: u32 = 1 << 2;
const RASR_ENABLE: u32 = 1;

static ENABLED: AtomicBool = AtomicBool::new(false);
static CONFIGURED: AtomicBool = AtomicBool::new(false);

fn ap_bits(access: super::RegionAccess) -> Result<u32, ProtError> {
    // AP encoding (privileged): 011 = RW, 010 = RO, 001 = RW priv-only style avoided.
    match (access.read, access.write) {
        (true, true) => Ok(0b011),
        (true, false) => Ok(0b010),
        (false, false) => Ok(0b000),
        (false, true) => Err(ProtError::Unsupported),
    }
}

/// Configure PMSAv7 regions. Returns failure for bad counts or alignments.
pub fn configure_regions(regions: &[Region]) -> ProtResult {
    if regions.len() > MAX_REGIONS {
        return Err(ProtError::TooManyRegions);
    }
    for (index, region) in regions.iter().enumerate() {
        if !cortex_m_validate::base_aligned(region.base, region.size) {
            return Err(ProtError::BadAlignment);
        }
        let size_field = cortex_m_validate::encode_size(region.size)?;
        let ap = ap_bits(region.access)?;
        let xn: u32 = u32::from(!region.access.execute);
        let rasr = RASR_ENABLE | (size_field << 1) | (ap << 24) | (xn << 28);

        // SAFETY: PMSAv7 register block is the architectural MPU on Cortex-M4F/M7.
        // Writes are ordered through the local volatile accessors.
        unsafe {
            core::ptr::write_volatile(MPU_RNR, index as u32);
            core::ptr::write_volatile(MPU_RBAR, region.base as u32);
            core::ptr::write_volatile(MPU_RASR, rasr);
        }
    }
    // Disable unused slots so stale regions cannot remain active.
    for index in regions.len()..MAX_REGIONS {
        // SAFETY: Clearing RASR for an unused region index.
        unsafe {
            core::ptr::write_volatile(MPU_RNR, index as u32);
            core::ptr::write_volatile(MPU_RASR, 0);
        }
    }
    CONFIGURED.store(true, Ordering::SeqCst);
    let _ = MPU_TYPE;
    Ok(())
}

/// Enable the MPU after regions were configured.
pub fn enable_protection() -> ProtResult {
    if !CONFIGURED.load(Ordering::SeqCst) {
        return Err(ProtError::Blocked);
    }
    // SAFETY: Architectural MPU control register.
    unsafe {
        core::ptr::write_volatile(MPU_CTRL, MPU_CTRL_ENABLE | MPU_CTRL_PRIVDEFENA);
    }
    ENABLED.store(true, Ordering::SeqCst);
    Ok(())
}

/// Disable the MPU.
pub fn disable_protection() -> ProtResult {
    // SAFETY: Architectural MPU control register.
    unsafe {
        core::ptr::write_volatile(MPU_CTRL, 0);
    }
    ENABLED.store(false, Ordering::SeqCst);
    Ok(())
}

/// Return whether the backend enabled the MPU.
pub fn protection_enabled() -> bool {
    ENABLED.load(Ordering::SeqCst)
}
