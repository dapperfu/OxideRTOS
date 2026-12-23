//! Rust port of NXP's basics/Heartbeats-cursor on oxidertos-hal and OxideRTOS.
//!
//! Eight static tasks: four send counters on FlexCAN_0 through a queue to the CAN TX task, the only
//! writer of mailboxes 0-3 (0x101 u32 +1 every 10 ms, 0x102 u16 +1 every 100 ms, 0x104 u8 +1 every
//! 1 s, 0x105 u8 -1 every 2 s from 255, big-endian, each sent after its first period); three toggle the
//! red, green and blue LED every 500, 250 and 125 ms with copies on PA0-PA2. The C example (src/main.c,
//! heartbeat_tasks.c, led_tasks.c, can_tx_task.c, flexcan0.c) is the gold standard.
//!
//! Not ported: the `heartbeat_diag` statistics, read only by a debugger or the C tests. The queue and the
//! counting semaphore come from the OxideRTOS heap (it has no static constructors for them). OxideRTOS
//! marks only its tick as an interrupt on the target, so a FromISR call from another handler fails; the
//! TX-complete flags are handled in the CAN TX task before it waits for a mailbox.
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
const PRIO_CAN_TX: u32 = 6;
const PRIO_U32: u32 = 5;
const PRIO_U16: u32 = 4;
const PRIO_LED: u32 = 3;
const PRIO_U8: u32 = 2;
const STACK: usize = 256;
const QUEUE_LENGTH: u32 = 8;
const MAILBOXES: u8 = 4;
const TX_TIMEOUT_MS: u32 = 20;
const LED_OFF: bool = true;
const LED_RED: u16 = board::LED_RED.0;
const LED_GREEN: u16 = board::LED_GREEN.0;
const LED_BLUE: u16 = board::LED_BLUE.0;
const PROBE_RED: u16 = 0; // PA0
const PROBE_GREEN: u16 = 1; // PA1
const PROBE_BLUE: u16 = 2; // PA2
const PIT_TS: u8 = 1;
const PORT_MAX_DELAY: TickType_t = TickType_t::MAX;

/// heartbeats.h heartbeat_frame_t.
#[repr(C)]
#[derive(Clone, Copy)]
struct Frame { queued_stamp: u32, id: u16, dlc: u8, pad: u8, data: [u8; 4] }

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
static TX_SEM: Handle = Handle::new();
static TIMEBASE_STARTED: AtomicU32 = AtomicU32::new(0);

/// heartbeat_timebase_start: PIT_0 channel 1 free-running, started once by the first caller.
fn timebase_start() {
    if TIMEBASE_STARTED.swap(1, Ordering::Relaxed) == 0 {
        pit::start(PIT_TS, 0, false);
    }
}
fn pit_now() -> u32 {
    pit::current(PIT_TS)
}

/// heartbeat_tasks.c publish: the payload's first `dlc` bytes, the rest 0, queued without waiting.
fn publish(id: u16, dlc: u8, payload: [u8; 4]) {
    let mut data = [0u8; 4];
    data[..dlc as usize].copy_from_slice(&payload[..dlc as usize]);
    let f = Frame { queued_stamp: pit_now(), id, dlc, pad: 0, data };
    // SAFETY: the queue holds Frame items; `f` is read during the call only.
    let _ = unsafe { xQueueSend(TX_QUEUE.get(), &f as *const Frame as *const c_void, 0) };
}

/// Purpose: heartbeat_tasks.c produce: wait one period from tick 0, then send, for ever.
/// Rationale: Unlike basics/Heartbeat, this example sends after each wait, so its first frames come one
///   period after the start; `make` turns the counter into big-endian bytes and steps it.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
fn produce(period_ms: u32, id: u16, dlc: u8, start: u32, step: fn(u32) -> u32) -> ! {
    vendor_rtos::start_tick_once();
    timebase_start();
    let mut last_wake: TickType_t = 0;
    let mut value = start;
    loop {
        // SAFETY: `last_wake` is this task's own.
        unsafe { xTaskDelayUntil(&mut last_wake, period_ms) };
        let be = value.to_be_bytes();
        let payload = match dlc {
            4 => be,
            2 => [be[2], be[3], 0, 0],
            _ => [be[3], 0, 0, 0],
        };
        publish(id, dlc, payload);
        value = step(value);
    }
}
extern "C" fn hb_u32(_: *mut c_void) {
    produce(10, 0x101, 4, 0, |v| v.wrapping_add(1))
}
extern "C" fn hb_u16(_: *mut c_void) {
    produce(100, 0x102, 2, 0, |v| (v + 1) & 0xFFFF)
}
extern "C" fn hb_u8_inc(_: *mut c_void) {
    produce(1000, 0x104, 1, 0, |v| (v + 1) & 0xFF)
}
extern "C" fn hb_u8_dec(_: *mut c_void) {
    produce(2000, 0x105, 1, 255, |v| v.wrapping_sub(1) & 0xFF)
}

/// led_tasks.c toggle_led: wait one period from tick 0, then toggle the LED and its probe.
fn toggle_led(led: u16, probe: u16, period_ms: u32) -> ! {
    vendor_rtos::start_tick_once();
    timebase_start();
    let mut last_wake: TickType_t = 0;
    loop {
        // SAFETY: `last_wake` is this task's own.
        unsafe { xTaskDelayUntil(&mut last_wake, period_ms) };
        siul2::toggle(led);
        siul2::toggle(probe);
    }
}
extern "C" fn led_red(_: *mut c_void) {
    toggle_led(LED_RED, PROBE_RED, 500)
}
extern "C" fn led_green(_: *mut c_void) {
    toggle_led(LED_GREEN, PROBE_GREEN, 250)
}
extern "C" fn led_blue(_: *mut c_void) {
    toggle_led(LED_BLUE, PROBE_BLUE, 125)
}

/// Purpose: flexcan0.c FlexCAN0_TxISR: one semaphore count back for each mailbox flag.
/// Rationale: Run by the CAN TX task, as an OxideRTOS FromISR call fails outside its tick handler here.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
fn tx_complete() {
    for mb in 0..MAILBOXES {
        if flexcan::FLEXCAN_0.flag(mb) {
            flexcan::FLEXCAN_0.clear_flag(mb);
            xSemaphoreGive(TX_SEM.get());
        }
    }
}

/// flexcan0.c abort_busy: give up every frame still waiting; each counts as a free mailbox again.
fn abort_busy() {
    vTaskEnterCritical();
    for mb in 0..MAILBOXES {
        if flexcan::FLEXCAN_0.abort_tx(mb) {
            xSemaphoreGive(TX_SEM.get());
        }
    }
    vTaskExitCritical();
}

/// Purpose: flexcan0.c flexcan0_submit: wait up to 20 ms for a mailbox, then load the first one not sending.
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
fn submit(f: &Frame) {
    tx_complete();
    if xQueueSemaphoreTake(TX_SEM.get(), TX_TIMEOUT_MS) != 1 {
        tx_complete();
        abort_busy();
        return;
    }
    let dlc = f.dlc.min(4);
    vTaskEnterCritical();
    // A mailbox sent since the take still has its flag; count it before `transmit` clears that flag.
    tx_complete();
    let frame = flexcan::Frame::new(flexcan::Id::Standard(f.id), &f.data[..dlc as usize]);
    let sent = (0..MAILBOXES).any(|mb| flexcan::FLEXCAN_0.transmit(mb, &frame).is_ok());
    vTaskExitCritical();
    if !sent {
        xSemaphoreGive(TX_SEM.get());
        abort_busy();
    }
}

/// can_tx_task.c CanTxTask: every queued frame to submit.
extern "C" fn can_tx(_: *mut c_void) {
    vendor_rtos::start_tick_once();
    let mut f = Frame { queued_stamp: 0, id: 0, dlc: 0, pad: 0, data: [0; 4] };
    loop {
        // SAFETY: the queue holds Frame items and `f` is one.
        if unsafe { xQueueReceive(TX_QUEUE.get(), &mut f as *mut Frame as *mut c_void, PORT_MAX_DELAY) } == 1 {
            submit(&f);
        }
    }
}

/// main.c led_pins_off: latches off, then the output buffers on.
fn led_pins_off() {
    for p in [LED_RED, LED_GREEN, LED_BLUE, PROBE_RED, PROBE_GREEN, PROBE_BLUE] {
        siul2::set(p, LED_OFF);
    }
    for p in [LED_RED, LED_GREEN, LED_BLUE, PROBE_RED, PROBE_GREEN, PROBE_BLUE] {
        siul2::mscr_modify(p, 0, siul2::OBE);
    }
}

/// main.c vApplicationStackOverflowHook: red and PA0 on, the others off, stop.
fn fatal() -> ! {
    vendor_rt::disable_interrupts();
    for p in [LED_GREEN, LED_BLUE, PROBE_GREEN, PROBE_BLUE] {
        siul2::set(p, LED_OFF);
    }
    siul2::set(LED_RED, false);
    siul2::set(PROBE_RED, false);
    loop {}
}

static TASKS: [Store<STACK>; 8] =
    [Store::new(), Store::new(), Store::new(), Store::new(), Store::new(), Store::new(), Store::new(), Store::new()];

/// Purpose: main.c main.
/// Rationale: Same order as C: INTC, gating (PIT_0, FlexCAN_0), system160mhz, LED pins, FlexCAN_0 with
///   TX mailboxes 0-3, the queue and semaphore, then CAN_TX, HB_U32, HB_U16, LED_B, LED_G, LED_R,
///   HB_U8I and HB_U8D, scheduler.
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
    led_pins_off();
    TX_SEM.set(xQueueCreateCountingSemaphore(MAILBOXES as u32, MAILBOXES as u32));
    let can = board::can0(flexcan::Timing::NXP_K500_40MHZ);
    for mb in 0..MAILBOXES {
        can.configure_tx(mb);
    }
    TX_QUEUE.set(xQueueCreate(QUEUE_LENGTH, core::mem::size_of::<Frame>() as u32));
    if TX_QUEUE.get().is_null() || TX_SEM.get().is_null() {
        fatal();
    }
    pit::enable(true);
    let n = core::ptr::null_mut();
    create(&TASKS[0], c"CAN_TX", can_tx, PRIO_CAN_TX, n);
    create(&TASKS[1], c"HB_U32", hb_u32, PRIO_U32, n);
    create(&TASKS[2], c"HB_U16", hb_u16, PRIO_U16, n);
    create(&TASKS[3], c"LED_B", led_blue, PRIO_LED, n);
    create(&TASKS[4], c"LED_G", led_green, PRIO_LED, n);
    create(&TASKS[5], c"LED_R", led_red, PRIO_LED, n);
    create(&TASKS[6], c"HB_U8I", hb_u8_inc, PRIO_U8, n);
    create(&TASKS[7], c"HB_U8D", hb_u8_dec, PRIO_U8, n);
    vTaskStartScheduler();
    fatal()
}
