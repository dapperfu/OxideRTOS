//! Portable memory-protection interface.
//!
//! @relation(SRS-PROT-001)
//! @relation(SRS-PROT-002)
//! @relation(SRS-PROT-003)
//!
//! Unsupported configurations fail closed. Backends never report success for an
//! unprogrammed protection unit.

/// Documented failure codes for protection requests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum ProtError {
    /// The active port has no protection backend.
    Unsupported = 1,
    /// Region base or size violates alignment rules.
    BadAlignment = 2,
    /// More regions were requested than the unit supports.
    TooManyRegions = 3,
    /// Backend is present but blocked pending reference manuals or programming.
    Blocked = 4,
    /// Protection is not currently enabled.
    NotEnabled = 5,
}

/// Access rights for one protection region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionAccess {
    /// Allow data reads.
    pub read: bool,
    /// Allow data writes.
    pub write: bool,
    /// Allow instruction fetch.
    pub execute: bool,
}

/// One portable protection region request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    /// Region base address.
    pub base: usize,
    /// Region size in bytes.
    pub size: usize,
    /// Access rights for the region.
    pub access: RegionAccess,
}

/// Result of a protection API call.
pub type ProtResult = Result<(), ProtError>;

#[cfg(any(oxide_port_cortex_m4f, oxide_port_cortex_m7))]
mod cortex_m;
#[cfg(oxide_port_e200)]
mod e200;
#[cfg(not(any(
    oxide_port_cortex_m4f,
    oxide_port_cortex_m7,
    oxide_port_e200,
)))]
mod unsupported;

#[cfg(any(oxide_port_cortex_m4f, oxide_port_cortex_m7))]
use cortex_m as backend;
#[cfg(oxide_port_e200)]
use e200 as backend;
#[cfg(not(any(
    oxide_port_cortex_m4f,
    oxide_port_cortex_m7,
    oxide_port_e200,
)))]
use unsupported as backend;

/// Configure protection regions for the active backend.
///
/// @relation(SRS-PROT-001)
pub fn configure_regions(regions: &[Region]) -> ProtResult {
    backend::configure_regions(regions)
}

/// Enable memory protection after a successful configure.
///
/// @relation(SRS-PROT-001)
pub fn enable_protection() -> ProtResult {
    backend::enable_protection()
}

/// Disable memory protection.
///
/// @relation(SRS-PROT-001)
pub fn disable_protection() -> ProtResult {
    backend::disable_protection()
}

/// Return whether the active backend reports protection as enabled.
pub fn protection_enabled() -> bool {
    backend::protection_enabled()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_or_blocked_never_silent_success() {
        // Host builds use the unsupported backend and must fail closed.
        let regions = [Region {
            base: 0x2000_0000,
            size: 256,
            access: RegionAccess {
                read: true,
                write: true,
                execute: false,
            },
        }];
        let cfg = configure_regions(&regions);
        assert!(cfg.is_err());
        assert_ne!(cfg, Ok(()));
        assert!(enable_protection().is_err());
        assert!(!protection_enabled());
    }

    #[test]
    fn cortex_m_validation_rejects_bad_size() {
        assert_eq!(
            crate::mpu::cortex_m_validate::encode_size(24),
            Err(ProtError::BadAlignment)
        );
        assert!(crate::mpu::cortex_m_validate::encode_size(32).is_ok());
        assert!(crate::mpu::cortex_m_validate::encode_size(256).is_ok());
    }
}

/// Shared Cortex-M size encoding used by the M4F backend and host unit tests.
///
/// @relation(SRS-PROT-002)
pub mod cortex_m_validate {
    use super::ProtError;

    /// Encode a PMSAv7 region size field, or return [`ProtError::BadAlignment`].
    pub fn encode_size(size: usize) -> Result<u32, ProtError> {
        if size < 32 || !size.is_power_of_two() {
            return Err(ProtError::BadAlignment);
        }
        // SIZE field is log2(size) - 1.
        let log = size.trailing_zeros();
        Ok(log.saturating_sub(1))
    }

    /// Return whether `base` is aligned to `size`.
    pub fn base_aligned(base: usize, size: usize) -> bool {
        size != 0 && (base & (size - 1)) == 0
    }
}
