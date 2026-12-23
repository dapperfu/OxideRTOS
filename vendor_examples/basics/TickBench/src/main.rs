//! Rust port of NXP's basics/TickBench, variant tick1k (the default build), on oxidertos-hal and OxideRTOS.
//!
//! Four rate-monotonic tasks (3000, 1024, 128 and 100 Hz) release on a 1 kHz tick with xTaskDelayUntil,
//! stamp each release on PIT_0 channel 1 and keep latency statistics in `bench_diag`; T1024 toggles the
//! green LED. A priority-1 task beats the red LED like a heart and dims blue from the potentiometer.
//! The C example (src/main.c, bench_tasks.c, bench_time.c, bench_heart.c, include/bench.h) is the gold
//! standard; the other four variants need tickless idle or the deadline timer and are not ported.
//!
//! Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
//!
//! UNTRACED DEMO — not part of the OxideRTOS requirements baseline or qualified build.
#![no_std]
#![no_main]

use core::cell::UnsafeCell;
use core::ffi::c_void;
use oxide_rtos::{vTaskEnterCritical, vTaskExitCritical, vTaskStartScheduler, xTaskDelayUntil, xTaskGetTickCount, TickType_t};
use oxidertos_hal::{adc, board, clock, intc, mc_me, pit, siul2};
use vendor_rt as _;
use vendor_rtos::{create, Store};

// include/bench.h, variant tick1k.
const VARIANT: u32 = 1;
const TICK_HZ: u32 = 1000;
const PIT_HZ: u32 = 40_000_000;
const TICK_COUNTS: u32 = PIT_HZ / TICK_HZ;
const WINDOW_S: u32 = 10;
const START_S: u32 = 1;
const TASKS: usize = 4;
const HEART_PRIORITY: u32 = 1;
const HEART_PERIOD_MS: u32 = 1000;
const HEART_PULSE_MS: u32 = 70;
const HEART_SECOND_MS: u32 = HEART_PERIOD_MS / 4;
const POT_PERIOD_MS: u32 = 10;
const POT_MAX: u32 = 4095;
const POT_CHANNEL: u8 = 6;
const PE12: u16 = 76;
const STACK_WORDS: usize = 256;
const WORK_LOOPS: u32 = 100;
const PAD_RED: u16 = board::LED_RED.0;
const PAD_GREEN: u16 = board::LED_GREEN.0;
const PAD_BLUE: u16 = board::LED_BLUE.0;
const LED_ON: bool = false;
const LED_OFF: bool = true;
const PIT_TS: u8 = 1;
const DIAG_MAGIC: u32 = 0x5442_4E43; // "TBNC"
const DIAG_VERSION: u32 = 3;

/// bench_tasks.c spec[]: name, rate, priority, pad toggled at each release.
const SPEC: [(&core::ffi::CStr, u32, u32, Option<u16>); TASKS] = [
    (c"T3000", 3000, 6, None),
    (c"T1024", 1024, 5, Some(PAD_GREEN)),
    (c"T128", 128, 4, None),
    (c"T100", 100, 3, None),
];

/// bench.h bench_task_stats_t, 40 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
struct TaskStats { releases: u32, missed: u32, lat_min: i32, lat_max: i32, period_min: u32, period_max: u32, lat_sum: i64, lat_sq: u64 }
/// Purpose: bench.h bench_diag_t, 256 bytes, the counters bench_sil.py reads from RAM.
/// Rationale: Same layout and symbol name as the C image, so the C example's tools read both.
/// Constraints: The idle and interrupt counters belong to the other variants' code and stay 0.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
#[repr(C)]
struct Diag {
    magic: u32, version: u32, variant: u32, tick_hz: u32, window_s: u32, start_s: u32, work_loops: u32,
    epoch_valid: u32, epoch: u64, task: [TaskStats; TASKS], tick_isrs: u64, deadline_isrs: u64, isr_counts: u64,
    idle_spin_counts: u64, idle_sleep_counts: u64, sleeps: u64, idle_hook_calls: u64,
}
struct DiagCell(UnsafeCell<Diag>);
// SAFETY: changed only inside critical sections or by the one task that owns a `task` entry.
unsafe impl Sync for DiagCell {}
const ZERO: TaskStats = TaskStats { releases: 0, missed: 0, lat_min: 0, lat_max: 0, period_min: 0, period_max: 0, lat_sum: 0, lat_sq: 0 };
#[no_mangle]
#[used]
static bench_diag: DiagCell = DiagCell(UnsafeCell::new(Diag {
    magic: DIAG_MAGIC, version: DIAG_VERSION, variant: VARIANT, tick_hz: TICK_HZ, window_s: WINDOW_S, start_s: START_S,
    work_loops: WORK_LOOPS, epoch_valid: 0, epoch: 0, task: [ZERO; TASKS], tick_isrs: 0, deadline_isrs: 0,
    isr_counts: 0, idle_spin_counts: 0, idle_sleep_counts: 0, sleeps: 0, idle_hook_calls: 0,
}));
fn diag() -> *mut Diag {
    bench_diag.0.get()
}

/// bench_time.c state: the 64-bit time stamp and the measurement window.
struct Time { last_lo: u32, hi: u32, epoch: u64, win_start: u64, win_end: u64 }
struct TimeCell(UnsafeCell<Time>);
// SAFETY: changed only inside critical sections.
unsafe impl Sync for TimeCell {}
static TIME: TimeCell = TimeCell(UnsafeCell::new(Time { last_lo: 0, hi: 0, epoch: 0, win_start: 0, win_end: 0 }));

/// bench_time.c bench_time_init: PIT_0 on, channel 1 free-running from 0xFFFFFFFF.
fn time_init() {
    pit::enable(true);
    pit::start(PIT_TS, 0, false);
}

/// bench_time.c bench_now: 64-bit count of 25 ns since channel 1 started.
fn now() -> u64 {
    vTaskEnterCritical();
    // SAFETY: inside the critical section.
    let t = unsafe { &mut *TIME.0.get() };
    let lo = !pit::current(PIT_TS);
    if lo < t.last_lo {
        t.hi += 1;
    }
    t.last_lo = lo;
    let v = ((t.hi as u64) << 32) | lo as u64;
    vTaskExitCritical();
    v
}

fn in_window(t: u64) -> bool {
    // SAFETY: written once in epoch_init before any task reads it.
    unsafe { (*diag()).epoch_valid != 0 && t >= (*TIME.0.get()).win_start && t < (*TIME.0.get()).win_end }
}

/// Purpose: bench_time.c bench_epoch_init: the PIT time of tick 0, set by the first task to run.
/// Rationale: Back-computed from the tick count and channel 0's count, as in C.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
fn epoch_init() {
    vTaskEnterCritical();
    // SAFETY: inside the critical section.
    unsafe {
        if (*diag()).epoch_valid == 0 {
            let mut ticks = xTaskGetTickCount() as u64;
            let cval = pit::current(0);
            let pending = pit::expired(0);
            let n = now();
            let reload = n - ((TICK_COUNTS - 1) - cval) as u64;
            if pending {
                ticks += 1;
            }
            let t = &mut *TIME.0.get();
            t.epoch = reload - ticks * TICK_COUNTS as u64;
            t.win_start = t.epoch + START_S as u64 * PIT_HZ as u64;
            t.win_end = t.win_start + WINDOW_S as u64 * PIT_HZ as u64;
            (*diag()).epoch = t.epoch;
            (*diag()).epoch_valid = 1;
        }
    }
    vTaskExitCritical();
}

/// bench_tasks.c grid_t: the exact due time of release n, epoch + ceil(n * 40 MHz / rate).
struct Grid { rate: u32, p_int: u32, p_rem: u32, frac: u32, n: u32, due: u64, prev: u64, have_prev: bool }
impl Grid {
    fn new(rate: u32) -> Self {
        // SAFETY: the epoch is set before any task builds its grid.
        let epoch = unsafe { (*TIME.0.get()).epoch };
        Grid { rate, p_int: PIT_HZ / rate, p_rem: PIT_HZ % rate, frac: rate - 1, n: 0, due: epoch, prev: 0, have_prev: false }
    }
    fn to(&mut self, n: u32) {
        while self.n < n {
            self.n += 1;
            self.due += self.p_int as u64;
            self.frac += self.p_rem;
            if self.frac >= self.rate {
                self.frac -= self.rate;
                self.due += 1;
            }
        }
    }
}

/// bench_tasks.c release: latency and period statistics of release n at time t, in the window only.
fn release(i: usize, g: &mut Grid, n: u32, t: u64) {
    g.to(n);
    if in_window(g.due) {
        // SAFETY: task i is the only writer of its entry.
        let s = unsafe { &mut (*diag()).task[i] };
        let lat = (t.wrapping_sub(g.due)) as i64 as i32;
        if s.releases == 0 {
            s.lat_min = lat;
            s.lat_max = lat;
            s.period_min = u32::MAX;
            s.period_max = 0;
        }
        s.lat_min = s.lat_min.min(lat);
        s.lat_max = s.lat_max.max(lat);
        s.lat_sum += lat as i64;
        s.lat_sq += (lat as i64 * lat as i64) as u64;
        if g.have_prev {
            let period = (t - g.prev) as u32;
            s.period_min = s.period_min.min(period);
            s.period_max = s.period_max.max(period);
        }
        if lat > g.p_int as i32 {
            s.missed += 1;
        }
        s.releases += 1;
    }
    g.prev = t;
    g.have_prev = true;
}

/// bench_tasks.c work: a fixed busy loop of 100 passes.
fn work() {
    let mut sink: u32 = 0;
    for k in 0..WORK_LOOPS {
        // SAFETY: a volatile local keeps the loop, as C's volatile sink.
        unsafe { core::ptr::write_volatile(&mut sink, core::ptr::read_volatile(&sink).wrapping_add(k)) };
    }
}

/// Purpose: bench_tasks.c bench_task, tick1k branch.
/// Rationale: Release n waits ceil(n * TICK_HZ / rate) ticks from tick 0, so each release is the first
///   tick at or after its exact due time.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
extern "C" fn bench_task(arg: *mut c_void) {
    vendor_rtos::start_tick_once();
    let i = arg as usize;
    let (_, rate, _, pad) = SPEC[i];
    epoch_init();
    let mut g = Grid::new(rate);
    let mut last_wake: TickType_t = 0;
    let k_int = TICK_HZ / rate;
    let k_rem = TICK_HZ % rate;
    let mut k_frac = rate - 1;
    let mut n: u32 = 0;
    loop {
        let t = now();
        let mut inc = k_int;
        if let Some(p) = pad {
            siul2::toggle(p);
        }
        release(i, &mut g, n, t);
        work();
        n += 1;
        k_frac += k_rem;
        if k_frac >= rate {
            k_frac -= rate;
            inc += 1;
        }
        if inc != 0 {
            // SAFETY: `last_wake` is this task's own.
            unsafe { xTaskDelayUntil(&mut last_wake, inc) };
        }
    }
}

fn heart_lit(ms: u32) -> bool {
    let t = ms % HEART_PERIOD_MS;
    t < HEART_PULSE_MS || (HEART_SECOND_MS..HEART_SECOND_MS + HEART_PULSE_MS).contains(&t)
}
fn pot_duty(raw: u32) -> u32 {
    (raw.min(POT_MAX) * POT_PERIOD_MS + POT_MAX / 2) / POT_MAX
}

/// bench_heart.c heart_task, tick1k branch: one release per tick from tick 0.
extern "C" fn heart_task(_: *mut c_void) {
    vendor_rtos::start_tick_once();
    let mut last_wake: TickType_t = 0;
    let mut n: u32 = 0;
    let mut duty: u32 = 0;
    loop {
        let phase = n % POT_PERIOD_MS;
        if phase == 0 {
            duty = pot_duty(adc::ADC_1.data(POT_CHANNEL) as u32);
        }
        siul2::set(PAD_RED, if heart_lit(n) { LED_ON } else { LED_OFF });
        siul2::set(PAD_BLUE, if phase < duty { LED_ON } else { LED_OFF });
        n = n.wrapping_add(1);
        // SAFETY: `last_wake` is this task's own.
        unsafe { xTaskDelayUntil(&mut last_wake, TICK_HZ / 1000) };
    }
}

/// bench_heart.c led_output: dark first, then GPIO and output buffer.
fn led_output(pad: u16) {
    siul2::set(pad, LED_OFF);
    siul2::mscr_modify(pad, 0xF, 0);
    siul2::mscr_modify(pad, 0, siul2::OBE);
}

fn fatal() -> ! {
    vendor_rt::disable_interrupts();
    siul2::set(PAD_GREEN, LED_OFF);
    siul2::set(PAD_BLUE, LED_OFF);
    siul2::set(PAD_RED, false);
    loop {}
}

static TASK: [Store<STACK_WORDS>; TASKS] = [Store::new(), Store::new(), Store::new(), Store::new()];
static HEART: Store<STACK_WORDS> = Store::new();

/// Purpose: main.c main.
/// Rationale: Same order as C: INTC, gating (PIT_0, ADC_1), system160mhz, green pad, red/blue pads and
///   ADC, PIT_0 channel 1 time stamp, the four bench tasks, the heart task, scheduler.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
#[no_mangle]
extern "C" fn _start() -> ! {
    intc::init();
    vendor_rtos::set_fatal(fatal);
    vendor_rtos::set_tick_hz(TICK_HZ);
    vendor_rtos::tick_vector();
    mc_me::set_run_pc(0, 0x0000_0000);
    mc_me::set_run_pc(1, 0x0000_00FE);
    mc_me::gate(mc_me::pctl::PIT_0, 1);
    mc_me::gate(mc_me::pctl::ADC_1, 1);
    let clocks = clock::init(clock::Pll0::MHZ160_FROM_40, board::XOSC_HZ);
    led_output(PAD_GREEN);
    led_output(PAD_RED);
    led_output(PAD_BLUE);
    clock::set_saradc_divider(5, clocks.sys_hz);
    siul2::analog(PE12);
    adc::ADC_1.calibrate();
    adc::ADC_1.scan_continuous(1 << POT_CHANNEL, true);
    time_init();
    for (i, s) in TASK.iter().enumerate() {
        create(s, SPEC[i].0, bench_task, SPEC[i].2, i as *mut c_void);
    }
    create(&HEART, c"Heart", heart_task, HEART_PRIORITY, core::ptr::null_mut());
    vTaskStartScheduler();
    fatal()
}
