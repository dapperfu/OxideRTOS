//! Fail-closed backend for ports without a protection unit binding.
//!
//! @relation(SRS-PROT-001)

use super::{ProtError, ProtResult, Region};

/// Reject configuration on unsupported platforms.
pub fn configure_regions(_regions: &[Region]) -> ProtResult {
    Err(ProtError::Unsupported)
}

/// Reject enable on unsupported platforms.
pub fn enable_protection() -> ProtResult {
    Err(ProtError::Unsupported)
}

/// Reject disable claims on unsupported platforms.
pub fn disable_protection() -> ProtResult {
    Err(ProtError::Unsupported)
}

/// Protection is never enabled on unsupported platforms.
pub fn protection_enabled() -> bool {
    false
}
