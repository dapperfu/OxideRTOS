//! Start the scheduler, run one task, and return.
//!
//! @relation(SRS-STATE-002)

use log::{info, Level, LevelFilter, Metadata, Record};
use oxide_rtos::{pdPASS, vTaskEndScheduler, vTaskStartScheduler, xTaskCreate};
use std::sync::atomic::{AtomicU32, Ordering};

static RAN: AtomicU32 = AtomicU32::new(0);

struct VerbosityLogger {
    verbosity: u8,
}

impl VerbosityLogger {
    fn allows(verbosity: u8, level: Level) -> bool {
        match verbosity {
            0 | 1 => matches!(level, Level::Error | Level::Warn | Level::Info),
            2 => matches!(level, Level::Error | Level::Warn | Level::Info | Level::Debug),
            _ => true,
        }
    }
}

impl log::Log for VerbosityLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        Self::allows(self.verbosity, metadata.level())
    }

    fn log(&self, record: &Record<'_>) {
        if self.enabled(record.metadata()) {
            eprintln!("{} {}", record.level(), record.args());
        }
    }

    fn flush(&self) {}
}

fn verbosity_from_args() -> u8 {
    std::env::args()
        .filter(|arg| arg.starts_with('-') && arg.chars().skip(1).all(|ch| ch == 'v'))
        .map(|arg| arg.chars().filter(|ch| *ch == 'v').count() as u8)
        .sum()
}

extern "C" fn worker(_arg: *mut core::ffi::c_void) {
    RAN.store(1, Ordering::SeqCst);
    vTaskEndScheduler();
}

fn main() {
    let verbosity = verbosity_from_args();
    let logger = Box::leak(Box::new(VerbosityLogger { verbosity }));
    log::set_logger(logger).expect("logger installs once");
    log::set_max_level(LevelFilter::Trace);
    info!("starting the scheduler");
    let code = xTaskCreate(
        Some(worker),
        c"worker".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    assert_eq!(RAN.load(Ordering::SeqCst), 1);
    info!("scheduler returned");
}
