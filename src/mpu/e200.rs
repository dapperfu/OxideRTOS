//! e200/MPC57xx protection backend.
//!
//! @relation(SRS-PROT-003)
//!
//! Required NXP MPU/SMPU reference manuals are not available in this tree.
//! The backend is explicitly BLOCKED and never reports success for an
//! unprogrammed unit.

use super::{ProtError, ProtResult, Region};

/// Always fail closed: manuals absent, unit not programmed.
pub fn configure_regions(_regions: &[Region]) -> ProtResult {
    Err(ProtError::Blocked)
}

/// Always fail closed: manuals absent, unit not programmed.
pub fn enable_protection() -> ProtResult {
    Err(ProtError::Blocked)
}

/// Disable is also blocked so callers cannot claim a programmed unit.
pub fn disable_protection() -> ProtResult {
    Err(ProtError::Blocked)
}

/// Protection is never enabled by this BLOCKED backend.
pub fn protection_enabled() -> bool {
    false
}
