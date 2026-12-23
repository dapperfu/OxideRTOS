//! Rust port of NXP's basics/HeartBeatCAN on oxidertos-hal and OxideRTOS.
//!
//! Three tasks. canhb (priority 4) owns four counters with absolute deadlines from tick 0 and sends each
//! on its own mailbox, little-endian: 0x100 u8 +1 every 1000 ms, 0x101 u8 -1 every 500 ms from 255,
//! 0x102 u16 +1 every 100 ms, 0x103 u16 -1 every 50 ms from 65535; the first release sends the initial
//! values, a late wake sends one frame and adds the missed periods, a busy mailbox skips the frame.
//! led (priority 2) breathes the green LED on eTimer_0 channel 5 at 20 kHz every 2 ms, from a phase
//! accumulator driven by STM_0 counts and a 256-entry envelope. pot (priority 1) reads ADC_1 channel 6
//! every 20 ms, averages the last four samples and sets the breathing frequency to 1 + 9 * pot/4095 Hz.
//! Red and blue stay off. The C example (src/*.c, drivers/*.c) is the gold standard.
//!
//! Differences that leave the outputs alone: the C build runs a tickless FreeRTOS fork on STM_0
//! channel 0; this port runs OxideRTOS on its 1 kHz PIT_0 tick, so PIT_0 is clocked here and not in C.
//! The C ADC end-of-chain interrupt notifies the pot task; an OxideRTOS FromISR call fails outside its
//! tick handler on this target, so the pot task waits for the end-of-chain flag itself, at most 2 ms
//! as the C task does. The hbc_diag statistics, read only by a debugger or the C tests, are not ported.
//!
//! Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
//!
//! UNTRACED DEMO — not part of the OxideRTOS requirements baseline or qualified build.
#![no_std]
#![no_main]

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{vTaskStartScheduler, xTaskDelayUntil, xTaskGetTickCount, TickType_t};
use oxidertos_hal::{adc, board, clock, etimer, flexcan, intc, mc_me, pit, siul2, stm};
use vendor_rt as _;
use vendor_rtos::{create, Store};

// include/heartbeat_config.h, include/board_config.h
const PAD_RED: u16 = 43;
const PAD_GREEN: u16 = 44;
const PAD_BLUE: u16 = 45;
const PAD_POT: u16 = 76;
const LED_OFF: bool = true;
const ETIMER_CH: u8 = 5;
const ADC_CH: u8 = 6;
const STM_HZ: u64 = 40_000_000;
const PWM_PERIOD: u16 = 8000; // 160 MHz / 20 kHz
const LED_UPDATE_MS: u32 = 2;
const POT_PERIOD_MS: u32 = 20;
const ADC_TIMEOUT_COUNTS: u32 = 2 * 40_000; // 2 ms of STM_0
const ADC_MAX: u32 = 4095;
const FREQ_Q16_ONE: u32 = 65536;
const PRIO_HEARTBEAT: u32 = 4;
const PRIO_LED: u32 = 2;
const PRIO_POT: u32 = 1;
const SSS_MASK: u32 = 0xF;

const LUT: [u16; 256] = [
    0, 3, 8, 15, 24, 36, 51, 68, 87, 108, 132, 158, 187, 218, 251, 286,
    324, 363, 405, 449, 496, 544, 595, 647, 702, 758, 817, 877, 939, 1003, 1069, 1137,
    1206, 1278, 1350, 1425, 1501, 1578, 1657, 1737, 1819, 1902, 1986, 2071, 2158, 2246, 2334, 2424,
    2515, 2606, 2699, 2792, 2886, 2981, 3076, 3172, 3268, 3365, 3462, 3559, 3657, 3755, 3853, 3951,
    4049, 4147, 4245, 4343, 4441, 4538, 4635, 4732, 4828, 4924, 5019, 5114, 5208, 5301, 5394, 5485,
    5576, 5666, 5754, 5842, 5929, 6014, 6098, 6181, 6263, 6343, 6422, 6499, 6575, 6650, 6722, 6794,
    6863, 6931, 6997, 7061, 7123, 7183, 7242, 7298, 7353, 7405, 7456, 7504, 7551, 7595, 7637, 7676,
    7714, 7749, 7782, 7813, 7842, 7868, 7892, 7913, 7932, 7949, 7964, 7976, 7985, 7992, 7997, 8000,
    8000, 7997, 7992, 7985, 7976, 7964, 7949, 7932, 7913, 7892, 7868, 7842, 7813, 7782, 7749, 7714,
    7676, 7637, 7595, 7551, 7504, 7456, 7405, 7353, 7298, 7242, 7183, 7123, 7061, 6997, 6931, 6863,
    6794, 6722, 6650, 6575, 6499, 6422, 6343, 6263, 6181, 6098, 6014, 5929, 5842, 5754, 5666, 5576,
    5485, 5394, 5301, 5208, 5114, 5019, 4924, 4828, 4732, 4635, 4538, 4441, 4343, 4245, 4147, 4049,
    3951, 3853, 3755, 3657, 3559, 3462, 3365, 3268, 3172, 3076, 2981, 2886, 2792, 2699, 2606, 2515,
    2424, 2334, 2246, 2158, 2071, 1986, 1902, 1819, 1737, 1657, 1578, 1501, 1425, 1350, 1278, 1206,
    1137, 1069, 1003, 939, 877, 817, 758, 702, 647, 595, 544, 496, 449, 405, 363, 324,
    286, 251, 218, 187, 158, 132, 108, 87, 68, 51, 36, 24, 15, 8, 3, 0,
];

/// led_envelope.c led_frequency_q16: written by the pot task, read by the LED task.
static FREQ_Q16: AtomicU32 = AtomicU32::new(FREQ_Q16_ONE);

/// heartbeat.h hbc_counter_t.
#[derive(Clone, Copy)]
struct Counter { value: u32, id: u16, modulus: u32, deadline: u32, period: u32, decrement: bool, dlc: u8 }

impl Counter {
    const fn new(value: u32, id: u16, modulus: u32, period: u32, decrement: bool, dlc: u8) -> Self {
        Counter { value, id, modulus, deadline: 0, period, decrement, dlc }
    }
    /// heartbeat_logic.c hbc_step: `steps` periods forward (or back) modulo the counter's range.
    fn step(&self, steps: u32) -> u32 {
        let w = steps % self.modulus;
        if self.decrement { (self.value + self.modulus - w) % self.modulus } else { (self.value + w) % self.modulus }
    }
    /// Purpose: heartbeat_logic.c hbc_counter_service: at or past the deadline, one frame and the deadline
    ///   moved past `now`, with every missed period added to the value.
    /// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
    fn service(&mut self, now: u32) -> Option<[u8; 2]> {
        let late = now.wrapping_sub(self.deadline) as i32;
        if late < 0 {
            return None;
        }
        let periods = late as u32 / self.period + 1;
        let send = self.step(periods - 1);
        self.value = self.step(periods);
        self.deadline = self.deadline.wrapping_add(periods * self.period);
        Some([send as u8, (send >> 8) as u8])
    }
}

/// Purpose: heartbeat.c heartbeat_task: send what is due in slot order, then sleep to the next deadline.
/// Rationale: Slot n uses mailbox n; flexcan.c flexcan_submit skips a frame whose mailbox still sends.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
extern "C" fn heartbeat(_: *mut c_void) {
    vendor_rtos::start_tick_once();
    let mut slots = [
        Counter::new(0, 0x100, 256, 1000, false, 1),
        Counter::new(255, 0x101, 256, 500, true, 1),
        Counter::new(0, 0x102, 65536, 100, false, 2),
        Counter::new(65535, 0x103, 65536, 50, true, 2),
    ];
    loop {
        let now = xTaskGetTickCount();
        for (mb, s) in slots.iter_mut().enumerate() {
            if let Some(data) = s.service(now) {
                let f = flexcan::Frame::new(flexcan::Id::Standard(s.id), &data[..s.dlc as usize]);
                let _ = flexcan::FLEXCAN_0.transmit(mb as u8, &f);
            }
        }
        let next = slots.iter().skip(1).fold(slots[0].deadline, |best, s| {
            if (s.deadline.wrapping_sub(best) as i32) < 0 { s.deadline } else { best }
        });
        let remain = next.wrapping_sub(now) as i32;
        if remain > 0 {
            let mut wake: TickType_t = now;
            // SAFETY: `wake` is this task's own.
            unsafe { xTaskDelayUntil(&mut wake, remain as u32) };
        }
    }
}

/// Purpose: led_envelope.c led_phase_advance: phase += freq * elapsed / STM_HZ cycles, in 2^-32 cycles.
/// Rationale: The C code computes floor(freq_q16 * elapsed * 2^16 / 40 MHz) mod 2^32 with 32-bit pieces
///   and a 64-bit shift-subtract division; this does the same division, so any 64-bit numerator matches.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
fn phase_advance(phase: u32, freq_q16: u32, elapsed: u32) -> u32 {
    let num = (freq_q16 as u64).wrapping_mul(elapsed as u64) << 16;
    phase.wrapping_add(div64_low(num, STM_HZ as u32))
}

/// tickless_time.c hbc_div64_low: the low 32 bits of a 64-by-32 quotient, by shift and subtract.
fn div64_low(num: u64, divisor: u32) -> u32 {
    let (mut rem, mut quot) = (0u64, 0u32);
    for i in 0..64 {
        rem = (rem << 1) | ((num >> (63 - i)) & 1);
        if rem >= divisor as u64 {
            rem -= divisor as u64;
            if i >= 32 {
                quot |= 1 << (63 - i);
            }
        }
    }
    quot
}

/// led_breathing.c led_task: every 2 ms the duty from the phase, as CMPLD2 (8000 clamped to 7999).
extern "C" fn led(_: *mut c_void) {
    vendor_rtos::start_tick_once();
    let mut phase = 0u32;
    let mut previous = stm::now();
    let mut wake = xTaskGetTickCount();
    loop {
        // SAFETY: `wake` is this task's own.
        unsafe { xTaskDelayUntil(&mut wake, LED_UPDATE_MS) };
        let now = stm::now();
        phase = phase_advance(phase, FREQ_Q16.load(Ordering::Relaxed), now.wrapping_sub(previous));
        previous = now;
        let duty = LUT[(phase >> 24) as usize].min(PWM_PERIOD - 1);
        etimer::ETIMER_0.set_compare2_load(ETIMER_CH, duty);
    }
}

/// led_envelope.c led_frequency_q16_from_adc with the 0-4095 span: 1 Hz to 10 Hz in Q16.
fn freq_from_adc(raw: u16) -> u32 {
    let raw = raw as u32;
    if raw == 0 {
        FREQ_Q16_ONE
    } else if raw >= ADC_MAX {
        10 * FREQ_Q16_ONE
    } else {
        FREQ_Q16_ONE + 9 * (raw * FREQ_Q16_ONE / ADC_MAX)
    }
}

/// Purpose: led_breathing.c pot_task: every 20 ms one ADC chain, the mean of the last four samples, the frequency.
/// Rationale: Waits on the end-of-chain flag for at most 2 ms, the C task's notification timeout; a
///   timeout keeps the old frequency, as in C.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
extern "C" fn pot(_: *mut c_void) {
    vendor_rtos::start_tick_once();
    let mut history = [0u16; 4];
    let (mut count, mut index) = (0usize, 0usize);
    let mut wake = xTaskGetTickCount();
    loop {
        // SAFETY: `wake` is this task's own.
        unsafe { xTaskDelayUntil(&mut wake, POT_PERIOD_MS) };
        adc::ADC_1.start_chain();
        let t0 = stm::now();
        let mut done = false;
        while stm::now().wrapping_sub(t0) < ADC_TIMEOUT_COUNTS {
            if adc::ADC_1.chain_done() {
                done = true;
                break;
            }
        }
        if done {
            let sample = adc::ADC_1.data(ADC_CH);
            adc::ADC_1.clear_chain();
            history[index] = sample;
            index = (index + 1) & 3;
            count = (count + 1).min(4);
            let sum: u32 = history[..count].iter().map(|&h| h as u32).sum();
            FREQ_Q16.store(freq_from_adc((sum / count as u32) as u16), Ordering::Relaxed);
        }
    }
}

/// main.c fatal: red on, stop.
fn fatal() -> ! {
    vendor_rt::disable_interrupts();
    siul2::set(PAD_RED, false);
    loop {}
}

static TASKS: [Store<256>; 3] = [Store::new(), Store::new(), Store::new()];

/// Purpose: main.c main.
/// Rationale: Same order as C: INTC, gating (FlexCAN_0, ADC_1, eTimer_0; PIT_0 for the OxideRTOS tick),
///   system160mhz, auxiliary clock 0 (eTimer 160 MHz, ADC 32 MHz), red and blue off, eTimer PWM, ADC,
///   FlexCAN_0 with TX mailboxes 0-3, STM_0 from 0, then canhb, led, pot and the scheduler.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
#[no_mangle]
extern "C" fn _start() -> ! {
    intc::init();
    vendor_rtos::set_fatal(fatal);
    vendor_rtos::tick_vector();
    mc_me::set_run_pc(0, 0x0000_0000);
    mc_me::set_run_pc(1, 0x0000_00FE);
    mc_me::gate(mc_me::pctl::FLEXCAN_0, 1);
    mc_me::gate(mc_me::pctl::ADC_1, 1);
    mc_me::gate(mc_me::pctl::ETIMER_0, 1);
    mc_me::gate(mc_me::pctl::PIT_0, 1);
    let clocks = clock::init(clock::Pll0::MHZ160_FROM_40, board::XOSC_HZ);
    clock::set_saradc_divider(5, clocks.sys_hz);
    for p in [PAD_RED, PAD_BLUE] {
        siul2::mscr_modify(p, SSS_MASK, siul2::OBE);
        siul2::set(p, LED_OFF);
    }
    // etimer_pwm.c sets SSS, OBE and SRC in three writes; the SIL pad model sees each one.
    siul2::mscr_modify(PAD_GREEN, SSS_MASK, 1);
    siul2::mscr_modify(PAD_GREEN, 0, siul2::OBE);
    siul2::mscr_modify(PAD_GREEN, 0, siul2::SRC_FULL);
    etimer::ETIMER_0.pwm_raw(ETIMER_CH, PWM_PERIOD, 0x3840, 0x8028, 0x0001, 0x8000);
    siul2::mscr_modify(PAD_POT, 0, siul2::APC);
    adc::ADC_1.calibrate();
    adc::ADC_1.oneshot(1 << ADC_CH, true);
    adc::ADC_1.clear_chain();
    let can = board::can0(flexcan::Timing::NXP_K500_40MHZ);
    for mb in 0..4 {
        can.configure_tx(mb);
    }
    stm::stop();
    stm::set_count(0);
    stm::disable_compare(0);
    stm::clear(0);
    stm::start(0, true);
    pit::enable(true);
    let n = core::ptr::null_mut();
    create(&TASKS[0], c"canhb", heartbeat, PRIO_HEARTBEAT, n);
    create(&TASKS[1], c"led", led, PRIO_LED, n);
    create(&TASKS[2], c"pot", pot, PRIO_POT, n);
    vTaskStartScheduler();
    fatal()
}
