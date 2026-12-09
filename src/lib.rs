//! OxideRTOS kernel library.
//!
//! @relation(SRS-DES-001)
//!
//! The qualified configuration is built with `--no-default-features --features qualified`.
//! That build does not link a host operating system. Verification hooks are a separate feature
//! used by host tests and are not part of the qualified configuration.

#![no_std]
#![deny(warnings)]
#![deny(clippy::all)]
#![deny(missing_docs)]
// FreeRTOS names, C ABI casts, and pedantic style conflict with the reference interface.
#![allow(clippy::pedantic)]
#![allow(non_snake_case)]
#![allow(non_camel_case_types)]
#![allow(non_upper_case_globals)]
#![allow(clippy::similar_names)]
#![allow(clippy::too_many_arguments)]
#![allow(clippy::cast_possible_truncation)]
#![allow(clippy::cast_sign_loss)]
#![allow(clippy::cast_possible_wrap)]
// C entry points dereference caller pointers. That is the FreeRTOS contract, not an unsafe Rust API.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

#[cfg(test)]
extern crate std;

/// @relation(SRS-DES-001)
pub mod config;
/// @relation(SRS-ADP-001)
pub mod types;

mod heap;
mod kernel;
/// @relation(SRS-PROT-001)
pub mod mpu;
mod port;

#[cfg(feature = "default-hooks")]
mod hooks;

pub use config::{
    configCHECK_FOR_STACK_OVERFLOW, configMAX_PRIORITIES, configMINIMAL_STACK_SIZE, configNUMBER_OF_CORES,
    configSUPPORT_DYNAMIC_ALLOCATION, configSUPPORT_STATIC_ALLOCATION, configTASK_NOTIFICATION_ARRAY_ENTRIES,
    configTICK_RATE_HZ, configTIMER_TASK_PRIORITY, configTOTAL_HEAP_SIZE, configUSE_16_BIT_TICKS, configUSE_IDLE_HOOK,
    configUSE_MALLOC_FAILED_HOOK, configUSE_MUTEXES, configUSE_PREEMPTION, configUSE_TICK_HOOK, configUSE_TIMERS,
    configUSE_TIME_SLICING,
};
pub use kernel::*;
pub use types::*;

#[cfg(oxide_port_cortex_m7)]
pub use port::m7_barriers;
#[cfg(oxide_port_cortex_m33)]
pub use port::m33_hooks;

#[cfg(feature = "test-hooks")]
pub use kernel::test_support::*;
