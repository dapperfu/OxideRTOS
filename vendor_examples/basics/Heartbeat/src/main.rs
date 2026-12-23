//! Rust port of NXP's basics/Heartbeat on oxidertos-hal and OxideRTOS.
//!
//! Four tasks send counters on FlexCAN_0 through a queue and a CAN TX task (0x101 u32 +1 every 10 ms,
//! 0x102 u16 +1 every 100 ms, 0x104 u8 +1 every 1 s, 0x105 u8 -1 every 2 s from 255, big-endian), and
//! three tasks toggle the red, green and blue LED every 500, 250 and 125 ms. The C example (src/main.c,
//! heartbeat_tasks.c, can_tx_task.c, flexcan0.c, led_tasks.c, heartbeat_codec.c) is the gold standard.
//!
//! Not ported: the `heartbeat_diag` timing and stack statistics, which only a debugger or the C tests
//! read. OxideRTOS has no static queue or counting-semaphore constructor, so both come from its heap.
//! On the target, OxideRTOS marks only its tick as an interrupt, so a FromISR call from another handler
//! fails; the TX-complete flags are therefore handled in the CAN TX task, before it waits for a mailbox,
//! instead of in a FlexCAN interrupt.
//!
//! Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
//!
//! UNTRACED DEMO — not part of the OxideRTOS requirements baseline or qualified build.
#![no_std]
#![no_main]

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use oxide_rtos::{
    vTaskEnterCritical, vTaskExitCritical, vTaskStartScheduler, xQueueCreate, xQueueCreateCountingSemaphore, xQueueReceive,
    xQueueSemaphoreTake, xQueueSend, xSemaphoreGive, xTaskDelayUntil, QueueHandle_t, TickType_t,
};
use oxidertos_hal::{board, clock, flexcan, intc, mc_me, pit, siul2};
use vendor_rt as _;
use vendor_rtos::{create, Store};

// include/heartbeat_config.h
const CAN_TX_PRIORITY: u32 = 6;
const HB_U32_PRIORITY: u32 = 5;
const HB_U16_PRIORITY: u32 = 4;
const LED_PRIORITY: u32 = 3;
const HB_U8_PRIORITY: u32 = 2;
const HB_STACK: usize = 192;
const CAN_TX_STACK: usize = 256;
const LED_STACK: usize = 160;
const QUEUE_LENGTH: u32 = 16;
const MAILBOXES: u8 = 4;
const MAILBOX_TIMEOUT_MS: u32 = 20;
const LED_ON: bool = false;
const LED_OFF: bool = true;
const PAD_RED: u16 = board::LED_RED.0;
const PAD_GREEN: u16 = board::LED_GREEN.0;
const PAD_BLUE: u16 = board::LED_BLUE.0;
const PIT_TS: u8 = 1;
const PORT_MAX_DELAY: TickType_t = TickType_t::MAX;

/// heartbeats.h hb_frame_t: what a heartbeat task queues for the CAN TX task.
#[repr(C)]
#[derive(Clone, Copy)]
struct HbFrame { release_ts: u32, id: u16, dlc: u8, msg: u8, data: [u8; 8] }

/// A handle written once in `_start` before the scheduler, read by tasks and the ISR afterwards.
struct Handle(AtomicU32);
impl Handle {
    const fn new() -> Self {
        Handle(AtomicU32::new(0))
    }
    fn set(&self, h: QueueHandle_t) {
        self.0.store(h as u32, Ordering::Relaxed)
    }
    fn get(&self) -> QueueHandle_t {
        self.0.load(Ordering::Relaxed) as QueueHandle_t
    }
}
static TX_QUEUE: Handle = Handle::new();
static MAILBOX_SEM: Handle = Handle::new();
/// can_tx_task.c mailbox_busy: bit n set while MB n holds a frame not yet sent.
static MAILBOX_BUSY: AtomicU32 = AtomicU32::new(0);

/// timing.c timing_now: PIT_0 channel 1 counts down from 0xFFFFFFFF; its complement counts up in 25 ns.
fn timing_now() -> u32 {
    !pit::current(PIT_TS)
}

/// heartbeat_codec.c hb_frame_make: the counter's low `dlc` bytes, most significant first.
fn frame_make(msg: u8, id: u16, dlc: u8, value: u32, ts: u32) -> HbFrame {
    let mut data = [0u8; 8];
    for i in 0..dlc as usize {
        data[i] = (value >> (8 * (dlc as usize - 1 - i))) as u8;
    }
    HbFrame { release_ts: ts, id: id & 0x7FF, dlc, msg, data }
}

/// can_tx_task.c can_tx_submit: queue without waiting; a full queue drops the frame.
fn submit(f: &HbFrame) {
    // SAFETY: the queue holds HbFrame items; `f` is read during the call only.
    let _ = unsafe { xQueueSend(TX_QUEUE.get(), f as *const HbFrame as *const c_void, 0) };
}

/// Purpose: heartbeat_tasks.c: one heartbeat task, released from tick 0 every `period_ms`.
/// Rationale: Each frame carries the counter before it advances, as in C; `step` is +1 or -1 with wrap.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
fn heartbeat(msg: u8, id: u16, dlc: u8, period_ms: u32, start: u32, step: fn(u32) -> u32) -> ! {
    vendor_rtos::start_tick_once();
    let mut last_wake: TickType_t = 0;
    let mut counter = start;
    loop {
        let f = frame_make(msg, id, dlc, counter, timing_now());
        submit(&f);
        counter = step(counter);
        // SAFETY: `last_wake` is this task's own.
        unsafe { xTaskDelayUntil(&mut last_wake, period_ms) };
    }
}
extern "C" fn hb_u32(_: *mut c_void) {
    heartbeat(0, 0x101, 4, 10, 0, |v| v.wrapping_add(1))
}
extern "C" fn hb_u16(_: *mut c_void) {
    heartbeat(1, 0x102, 2, 100, 0, |v| (v + 1) & 0xFFFF)
}
extern "C" fn hb_u8_inc(_: *mut c_void) {
    heartbeat(2, 0x104, 1, 1000, 0, |v| (v + 1) & 0xFF)
}
extern "C" fn hb_u8_dec(_: *mut c_void) {
    heartbeat(3, 0x105, 1, 2000, 255, |v| v.wrapping_sub(1) & 0xFF)
}

/// led_tasks.c led_loop: toggle the pad every `toggle_ms`, from tick 0.
fn led_loop(pad: u16, toggle_ms: u32) -> ! {
    vendor_rtos::start_tick_once();
    let mut last_wake: TickType_t = 0;
    loop {
        siul2::toggle(pad);
        // SAFETY: `last_wake` is this task's own.
        unsafe { xTaskDelayUntil(&mut last_wake, toggle_ms) };
    }
}
extern "C" fn led_red(_: *mut c_void) {
    led_loop(PAD_RED, 500)
}
extern "C" fn led_green(_: *mut c_void) {
    led_loop(PAD_GREEN, 250)
}
extern "C" fn led_blue(_: *mut c_void) {
    led_loop(PAD_BLUE, 125)
}

/// can_tx_task.c abort_pending: after a mailbox timeout, take back every mailbox still holding a frame.
fn abort_pending() {
    for mb in 0..MAILBOXES {
        let bit = 1u32 << mb;
        if MAILBOX_BUSY.load(Ordering::Relaxed) & bit == 0 || !flexcan::FLEXCAN_0.abort_tx(mb) {
            continue;
        }
        vTaskEnterCritical();
        if MAILBOX_BUSY.load(Ordering::Relaxed) & bit != 0 {
            MAILBOX_BUSY.fetch_and(!bit, Ordering::Relaxed);
            xSemaphoreGive(MAILBOX_SEM.get());
        }
        vTaskExitCritical();
    }
}

/// can_tx_task.c claim_mailbox: the lowest free of MB0-3.
fn claim_mailbox() -> u8 {
    vTaskEnterCritical();
    let busy = MAILBOX_BUSY.load(Ordering::Relaxed);
    let mb = (0..MAILBOXES).find(|m| busy & (1 << m) == 0).unwrap_or_else(|| fatal());
    MAILBOX_BUSY.store(busy | (1 << mb), Ordering::Relaxed);
    vTaskExitCritical();
    mb
}

/// Purpose: can_tx_task.c CanTxTask: frames from the queue into a free mailbox.
/// Rationale: The counting semaphore counts free mailboxes; after 20 ms without one, pending frames are
///   aborted, and if still none is free this frame is dropped, as in C. Sent mailboxes are freed first.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
extern "C" fn can_tx(_: *mut c_void) {
    vendor_rtos::start_tick_once();
    let mut f = HbFrame { release_ts: 0, id: 0, dlc: 0, msg: 0, data: [0; 8] };
    loop {
        // SAFETY: the queue holds HbFrame items and `f` is one.
        unsafe { xQueueReceive(TX_QUEUE.get(), &mut f as *mut HbFrame as *mut c_void, PORT_MAX_DELAY) };
        tx_complete();
        if xQueueSemaphoreTake(MAILBOX_SEM.get(), MAILBOX_TIMEOUT_MS) != 1 {
            tx_complete();
            abort_pending();
            if xQueueSemaphoreTake(MAILBOX_SEM.get(), 0) != 1 {
                continue;
            }
        }
        let mb = claim_mailbox();
        let frame = flexcan::Frame::new(flexcan::Id::Standard(f.id), &f.data[..f.dlc as usize]);
        let _ = flexcan::FLEXCAN_0.transmit(mb, &frame);
    }
}

/// Purpose: flexcan0.c CAN0_MB0_3_ISR and can_tx_complete_from_isr: each sent mailbox is free again.
/// Rationale: Run by the CAN TX task before it takes a mailbox, as an OxideRTOS FromISR call fails outside
///   the tick handler on this port; a frame takes about 0.2 ms on the bus, so a mailbox sent since the
///   last frame is found free here as the interrupt would have freed it.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
fn tx_complete() {
    for mb in 0..MAILBOXES {
        if flexcan::FLEXCAN_0.flag(mb) {
            flexcan::FLEXCAN_0.clear_flag(mb);
            let bit = 1u32 << mb;
            vTaskEnterCritical();
            if MAILBOX_BUSY.load(Ordering::Relaxed) & bit != 0 {
                MAILBOX_BUSY.fetch_and(!bit, Ordering::Relaxed);
                xSemaphoreGive(MAILBOX_SEM.get());
            }
            vTaskExitCritical();
        }
    }
}

/// led_tasks.c led_init: off first, then GPIO and output buffer.
fn led_init() {
    for pad in [PAD_RED, PAD_GREEN, PAD_BLUE] {
        siul2::set(pad, LED_OFF);
        siul2::mscr_modify(pad, 0xF, 0);
        siul2::mscr_modify(pad, 0, siul2::OBE);
    }
}

fn fatal() -> ! {
    vendor_rt::disable_interrupts();
    siul2::set(PAD_GREEN, LED_OFF);
    siul2::set(PAD_BLUE, LED_OFF);
    siul2::set(PAD_RED, LED_ON);
    loop {}
}

static CAN_TX: Store<CAN_TX_STACK> = Store::new();
static HB: [Store<HB_STACK>; 4] = [Store::new(), Store::new(), Store::new(), Store::new()];
static LED: [Store<LED_STACK>; 3] = [Store::new(), Store::new(), Store::new()];

/// Purpose: main.c main.
/// Rationale: Same order as C: INTC, gating (PIT_0, FlexCAN_0), system160mhz, LEDs, FlexCAN_0 with TX
///   mailboxes 0-3, PIT_0 channel 1 time stamp, CAN TX task with queue and
///   semaphore, heartbeat tasks, LED tasks (blue, green, red), scheduler.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
#[no_mangle]
extern "C" fn _start() -> ! {
    intc::init();
    vendor_rtos::set_fatal(fatal);
    vendor_rtos::tick_vector();
    mc_me::set_run_pc(0, 0x0000_0000);
    mc_me::set_run_pc(1, 0x0000_00FE);
    mc_me::gate(mc_me::pctl::PIT_0, 1);
    mc_me::gate(mc_me::pctl::FLEXCAN_0, 1);
    let _ = clock::init(clock::Pll0::MHZ160_FROM_40, board::XOSC_HZ);
    led_init();

    let can = board::can0(flexcan::Timing::NXP_K500_40MHZ);
    for mb in 0..MAILBOXES {
        can.configure_tx(mb);
        can.clear_flag(mb);
    }

    pit::enable(true);
    pit::start(PIT_TS, 0, false);

    TX_QUEUE.set(xQueueCreate(QUEUE_LENGTH, core::mem::size_of::<HbFrame>() as u32));
    MAILBOX_SEM.set(xQueueCreateCountingSemaphore(MAILBOXES as u32, MAILBOXES as u32));
    if TX_QUEUE.get().is_null() || MAILBOX_SEM.get().is_null() {
        fatal();
    }
    create(&CAN_TX, c"CanTx", can_tx, CAN_TX_PRIORITY, core::ptr::null_mut());
    create(&HB[0], c"HB_U32", hb_u32, HB_U32_PRIORITY, core::ptr::null_mut());
    create(&HB[1], c"HB_U16", hb_u16, HB_U16_PRIORITY, core::ptr::null_mut());
    create(&HB[2], c"HB_U8_INC", hb_u8_inc, HB_U8_PRIORITY, core::ptr::null_mut());
    create(&HB[3], c"HB_U8_DEC", hb_u8_dec, HB_U8_PRIORITY, core::ptr::null_mut());
    create(&LED[0], c"LedBlue", led_blue, LED_PRIORITY, core::ptr::null_mut());
    create(&LED[1], c"LedGreen", led_green, LED_PRIORITY, core::ptr::null_mut());
    create(&LED[2], c"LedRed", led_red, LED_PRIORITY, core::ptr::null_mut());
    vTaskStartScheduler();
    fatal()
}
