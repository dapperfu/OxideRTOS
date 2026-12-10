//! Events, notifications, stream buffers, and software timers.
//!
//! @relation(SRS-EVT-001)

use super::{Kernel, Task, WakeLink};
use crate::config::{self, configMAX_PRIORITIES, configTIMER_QUEUE_LENGTH};
use crate::types::*;
use core::ffi::{c_char, c_void};
use core::ptr;

const MAX_PRIO: usize = configMAX_PRIORITIES;
const NOTIFY_IDLE: u8 = 0;
const NOTIFY_WAITING: u8 = 1;
const NOTIFY_PENDING: u8 = 2;

/// @relation(SRS-TMR-003)
pub const tmrCOMMAND_EXECUTE_CALLBACK: BaseType_t = -1;
/// @relation(SRS-TMR-003)
pub const tmrCOMMAND_START: BaseType_t = 1;
/// @relation(SRS-TMR-003)
pub const tmrCOMMAND_RESET: BaseType_t = 2;
/// @relation(SRS-TMR-003)
pub const tmrCOMMAND_STOP: BaseType_t = 3;
/// @relation(SRS-TMR-003)
pub const tmrCOMMAND_CHANGE_PERIOD: BaseType_t = 4;
/// @relation(SRS-TMR-003)
pub const tmrCOMMAND_DELETE: BaseType_t = 5;
/// @relation(SRS-TMR-003)
pub const tmrCOMMAND_START_FROM_ISR: BaseType_t = 6;
/// @relation(SRS-TMR-003)
pub const tmrCOMMAND_RESET_FROM_ISR: BaseType_t = 7;
/// @relation(SRS-TMR-003)
pub const tmrCOMMAND_STOP_FROM_ISR: BaseType_t = 8;
/// @relation(SRS-TMR-003)
pub const tmrCOMMAND_CHANGE_PERIOD_FROM_ISR: BaseType_t = 9;

#[repr(C, align(16))]
pub(super) struct EventGroup {
    bits: u32,
    head: [*mut Task; MAX_PRIO],
    tail: [*mut Task; MAX_PRIO],
    bmp: u32,
    live: bool,
    static_alloc: bool,
}

#[repr(C, align(16))]
pub(super) struct Stream {
    buf: *mut u8,
    cap: usize,
    head: usize,
    tail: usize,
    count: usize,
    trigger: usize,
    message: bool,
    send_wait: *mut Task,
    recv_wait: *mut Task,
    /// @relation(IRS-API-004)
    /// A stream batching buffer: the reader waits until more than the trigger level is stored.
    batching: bool,
    /// @relation(IRS-API-004)
    /// The notification index the reference API reports for this buffer.
    notify_index: UBaseType_t,
    static_alloc: bool,
    owned: *mut u8,
    live: bool,
}

#[repr(C, align(16))]
pub(super) struct Timer {
    name: [u8; 16],
    period: u32,
    expiry: u32,
    auto: bool,
    active: bool,
    callback: TimerCallbackFunction_t,
    id: *mut c_void,
    wake: WakeLink,
    static_alloc: bool,
    live: bool,
}

#[repr(C)]
pub(super) struct TimerCmd {
    kind: u32,
    timer: *mut Timer,
    value: u32,
    func: PendedFunction_t,
    arg: *mut c_void,
    arg2: u32,
}

const _: () = assert!(core::mem::size_of::<TimerCmd>() <= 64);
const _: () = assert!(core::mem::size_of::<EventGroup>() <= core::mem::size_of::<StaticEventGroup_t>());
const _: () = assert!(core::mem::size_of::<Stream>() <= core::mem::size_of::<StaticStreamBuffer_t>());
const _: () = assert!(core::mem::size_of::<Timer>() <= core::mem::size_of::<StaticTimer_t>());

struct Fire {
    callback: TimerCallbackFunction_t,
    handle: TimerHandle_t,
    func: PendedFunction_t,
    arg: *mut c_void,
    arg2: u32,
}

/// @relation(SRS-EVT-005)
///
/// Application bits of an event group for the configured tick width. The other bits are kept for the kernel.
fn app_bits() -> u32 {
    config::event_application_bits(config::configUSE_16_BIT_TICKS != 0)
}

pub(super) fn clear_event_wait(k: &mut Kernel, task: *mut Task) {
    if task.is_null() {
        return;
    }
    let group = unsafe { (*task).event_group };
    if group.is_null() {
        return;
    }
    unlink_event(group, task);
    unsafe {
        (*task).event_group = ptr::null_mut();
    }
    let _ = k;
}

pub(super) fn clear_stream_wait(task: *mut Task) {
    if task.is_null() {
        return;
    }
    let stream = unsafe { (*task).stream };
    if stream.is_null() {
        return;
    }
    unsafe {
        if (*stream).send_wait == task {
            (*stream).send_wait = ptr::null_mut();
        }
        if (*stream).recv_wait == task {
            (*stream).recv_wait = ptr::null_mut();
        }
        (*task).stream = ptr::null_mut();
    }
}

fn unlink_event(group: *mut EventGroup, task: *mut Task) {
    unsafe {
        let prio = (*task).wait_prio.min(MAX_PRIO - 1);
        let prev = (*task).wait_prev;
        let next = (*task).wait_next;
        if prev.is_null() {
            if (*group).head[prio] == task {
                (*group).head[prio] = next;
            }
        } else {
            (*prev).wait_next = next;
        }
        if next.is_null() {
            if (*group).tail[prio] == task {
                (*group).tail[prio] = prev;
            }
        } else {
            (*next).wait_prev = prev;
        }
        (*task).wait_next = ptr::null_mut();
        (*task).wait_prev = ptr::null_mut();
        (*task).event_group = ptr::null_mut();
        if (*group).head[prio].is_null() {
            (*group).bmp &= !(1 << prio);
        }
    }
}

fn link_event(group: *mut EventGroup, task: *mut Task) {
    unsafe {
        let prio = (*task).eff_prio.min(MAX_PRIO - 1);
        (*task).wait_prio = prio;
        (*task).wait_next = ptr::null_mut();
        (*task).wait_prev = (*group).tail[prio];
        if (*group).tail[prio].is_null() {
            (*group).head[prio] = task;
        } else {
            (*(*group).tail[prio]).wait_next = task;
        }
        (*group).tail[prio] = task;
        (*group).bmp |= 1 << prio;
        (*task).event_group = group;
    }
}

fn matched(bits: u32, wait: u32, all: bool) -> bool {
    if wait == 0 {
        return false;
    }
    if all {
        bits & wait == wait
    } else {
        bits & wait != 0
    }
}

fn wake_matching(k: &mut Kernel, group: *mut EventGroup) {
    unsafe {
        let mut bmp = (*group).bmp;
        while bmp != 0 {
            let prio = 31 - bmp.leading_zeros() as usize;
            let mut task = (*group).head[prio];
            while !task.is_null() {
                let next = (*task).wait_next;
                if matched((*group).bits, (*task).event_wait, (*task).event_all) {
                    (*task).event_got = (*group).bits;
                    if (*task).event_clear {
                        (*group).bits &= !(*task).event_wait;
                    }
                    unlink_event(group, task);
                    k.wake_task(task, true);
                }
                task = next;
            }
            bmp &= !(1 << prio);
        }
    }
}

fn event_wait_step(
    k: &mut Kernel,
    group: *mut EventGroup,
    bits: u32,
    all: bool,
    clear: bool,
    wait: TickType_t,
) -> (super::queue::Step, EventBits_t) {
    use super::queue::Step;
    if group.is_null() || unsafe { !(*group).live } {
        return (Step::Done(pdFAIL), 0);
    }
    let bits = bits & app_bits();
    let task = k.current;
    unsafe {
        if !task.is_null() && (*task).event_ok {
            (*task).event_ok = false;
            return (Step::Done(pdPASS), (*task).event_got);
        }
        if !task.is_null() && (*task).timed_out {
            // @relation(SRS-STATE-007)
            (*task).timed_out = false;
            return (Step::Done(pdFAIL), (*group).bits);
        }
        if matched((*group).bits, bits, all) {
            let got = (*group).bits;
            if clear {
                (*group).bits &= !bits;
            }
            return (Step::Done(pdPASS), got);
        }
    }
    if wait == 0 || !k.task_context() {
        // @relation(SRS-STATE-003)
        if !k.task_context() && wait != 0 {
            k.asserts_fire();
        }
        return (Step::Done(pdFAIL), unsafe { (*group).bits });
    }
    unsafe {
        (*task).event_wait = bits;
        (*task).event_all = all;
        (*task).event_clear = clear;
    }
    link_event(group, task);
    let wake = if wait == portMAX_DELAY {
        None
    } else {
        // @relation(SRS-STATE-007)
        Some(k.tick.wrapping_add(wait))
    };
    k.block_current(wake, ptr::null_mut(), false);
    unsafe {
        (*task).on_event = true;
    }
    (Step::Blocked, 0)
}

/// @relation(SRS-NTF-001)
///
/// Map a notification index into the task array of `configTASK_NOTIFICATION_ARRAY_ENTRIES` entries.
/// An index outside the array pends the assertion hook, as `configASSERT` does in the reference.
/// The caller runs the hook after it leaves the kernel.
fn notify_index(index: UBaseType_t) -> Option<usize> {
    let index = index as usize;
    if index < config::configTASK_NOTIFICATION_ARRAY_ENTRIES {
        Some(index)
    } else {
        super::run::pend_assert();
        None
    }
}

fn notify_apply(task: *mut Task, index: usize, action: eNotifyAction, value: u32) -> bool {
    unsafe {
        let pending = (*task).notify_state[index] == NOTIFY_PENDING;
        match action {
            // @relation(LLR-NTF-002-01)
            eNotifyAction::eNoAction => {}
            // @relation(LLR-NTF-002-02)
            eNotifyAction::eSetBits => (*task).notify_value[index] |= value,
            // @relation(LLR-NTF-002-03)
            eNotifyAction::eIncrement => {
                (*task).notify_value[index] = (*task).notify_value[index].wrapping_add(1);
            }
            // @relation(LLR-NTF-002-04)
            eNotifyAction::eSetValueWithOverwrite => (*task).notify_value[index] = value,
            // @relation(LLR-NTF-002-05)
            eNotifyAction::eSetValueWithoutOverwrite => {
                if pending {
                    return false;
                }
                (*task).notify_value[index] = value;
            }
        }
        (*task).notify_state[index] = NOTIFY_PENDING;
        true
    }
}

fn notify_step(k: &mut Kernel, task: *mut Task, index: usize, action: eNotifyAction, value: u32) -> super::queue::Step {
    use super::queue::Step;
    if task.is_null() || unsafe { !(*task).live } {
        return Step::Done(pdFAIL);
    }
    if !notify_apply(task, index, action, value) {
        return Step::Done(pdFAIL);
    }
    unsafe {
        if (*task).waiting_notify && (*task).notify_wait as usize == index {
            (*task).event_got = (*task).notify_value[index];
            k.wake_task(task, true);
        }
    }
    Step::Done(pdPASS)
}

fn notify_wait_step(
    k: &mut Kernel,
    index: usize,
    clear_entry: u32,
    clear_exit: u32,
    out: *mut u32,
    wait: TickType_t,
    take: bool,
    clear_count: bool,
) -> (super::queue::Step, u32) {
    use super::queue::Step;
    let task = k.current;
    // @relation(SRS-STATE-003)
    if task.is_null() || !k.task_context() {
        if wait != 0 {
            k.asserts_fire();
        }
        return (Step::Done(pdFAIL), 0);
    }
    unsafe {
        if (*task).event_ok && (*task).notify_wait as usize == index {
            (*task).event_ok = false;
            let value = (*task).notify_value[index];
            if take {
                if clear_count {
                    (*task).notify_value[index] = 0;
                } else if value > 0 {
                    (*task).notify_value[index] = value - 1;
                }
                (*task).notify_state[index] = NOTIFY_IDLE;
                return (Step::Done(value as BaseType_t), value);
            }
            (*task).notify_value[index] &= !clear_exit;
            (*task).notify_state[index] = NOTIFY_IDLE;
            if !out.is_null() {
                *out = value;
            }
            return (Step::Done(pdPASS), value);
        }
        if (*task).timed_out {
            // @relation(SRS-STATE-007)
            (*task).timed_out = false;
            let value = (*task).notify_value[index];
            if !out.is_null() {
                *out = value;
            }
            return (Step::Done(if take { 0 } else { pdFAIL }), value);
        }
        let pending = (*task).notify_state[index] == NOTIFY_PENDING;
        let ready = if take {
            (*task).notify_value[index] != 0
        } else {
            pending
        };
        // @relation(SRS-NTF-003)
        // The entry bits clear only when no notification is pending.
        if !(*task).waiting_notify && !take && !pending {
            (*task).notify_value[index] &= !clear_entry;
        }
        if ready || (*task).notify_state[index] == NOTIFY_PENDING && !take {
            let value = (*task).notify_value[index];
            if take {
                if clear_count {
                    (*task).notify_value[index] = 0;
                } else if value > 0 {
                    (*task).notify_value[index] = value - 1;
                }
            } else {
                (*task).notify_value[index] &= !clear_exit;
            }
            (*task).notify_state[index] = NOTIFY_IDLE;
            if !out.is_null() {
                *out = value;
            }
            return (Step::Done(if take { value as BaseType_t } else { pdPASS }), value);
        }
    }
    if wait == 0 {
        // @relation(SRS-NTF-003)
        // A wait that does not block still reports the current value.
        let value = unsafe { (*task).notify_value[index] };
        if !take && !out.is_null() {
            unsafe { *out = value };
        }
        return (Step::Done(if take { 0 } else { pdFAIL }), value);
    }
    unsafe {
        (*task).waiting_notify = true;
        (*task).notify_wait = index as u8;
        (*task).notify_state[index] = NOTIFY_WAITING;
    }
    let wake = if wait == portMAX_DELAY {
        None
    } else {
        // @relation(SRS-STATE-007)
        Some(k.tick.wrapping_add(wait))
    };
    k.block_current(wake, ptr::null_mut(), false);
    unsafe {
        (*task).waiting_notify = true;
    }
    (Step::Blocked, 0)
}

fn stream_space(stream: *mut Stream) -> usize {
    unsafe { (*stream).cap.saturating_sub((*stream).count) }
}

fn stream_write(stream: *mut Stream, data: *const u8, len: usize) -> usize {
    let space = stream_space(stream);
    let n = len.min(space);
    unsafe {
        for i in 0..n {
            let byte = *data.add(i);
            *(*stream).buf.add((*stream).head) = byte;
            (*stream).head = ((*stream).head + 1) % (*stream).cap;
        }
        (*stream).count += n;
    }
    n
}

fn stream_read(stream: *mut Stream, data: *mut u8, len: usize) -> usize {
    unsafe {
        let n = len.min((*stream).count);
        for i in 0..n {
            if !data.is_null() {
                *data.add(i) = *(*stream).buf.add((*stream).tail);
            }
            (*stream).tail = ((*stream).tail + 1) % (*stream).cap;
        }
        (*stream).count -= n;
        n
    }
}

fn wake_stream(k: &mut Kernel, task: *mut Task) {
    if task.is_null() {
        return;
    }
    unsafe {
        (*task).event_got = 1;
    }
    k.wake_task(task, true);
}

fn stream_send_step(
    k: &mut Kernel,
    stream: *mut Stream,
    data: *const c_void,
    len: usize,
    wait: TickType_t,
) -> (super::queue::Step, usize) {
    use super::queue::Step;
    if stream.is_null() || unsafe { !(*stream).live } || data.is_null() {
        return (Step::Done(pdFAIL), 0);
    }
    let task = k.current;
    unsafe {
        if !task.is_null() && (*task).event_ok && (*task).stream == stream {
            (*task).event_ok = false;
        }
        let mut last = false;
        if !task.is_null() && (*task).timed_out && (*task).stream.is_null() && (*stream).send_wait.is_null() {
            // @relation(SRS-STATE-007)
            (*task).timed_out = false;
            if (*stream).message {
                return (Step::Done(pdFAIL), 0);
            }
            // @relation(SRS-BUF-002)
            // After the wait ends, the send writes what fits.
            last = true;
        }
        if (*stream).message {
            let need = len.saturating_add(4);
            if need > (*stream).cap {
                return (Step::Done(pdFAIL), 0);
            }
            if stream_space(stream) >= need {
                let prefix = (len as u32).to_ne_bytes();
                stream_write(stream, prefix.as_ptr(), 4);
                stream_write(stream, data.cast(), len);
                if (*stream).count >= (*stream).trigger {
                    let waiter = (*stream).recv_wait;
                    (*stream).recv_wait = ptr::null_mut();
                    wake_stream(k, waiter);
                }
                return (Step::Done(pdPASS), len);
            }
        } else {
            // @relation(SRS-BUF-002)
            // A task send with a wait blocks until the whole request fits, capped at the
            // buffer size, or the wait ends. A send without a wait writes what fits now.
            let required = len.min((*stream).cap);
            let blocks = wait != 0 && k.task_context() && !last;
            if stream_space(stream) >= required || !blocks {
                let wrote = stream_write(stream, data.cast(), len);
                // @relation(IRS-API-004)
                // A batching buffer wakes its reader only when more than the trigger level is stored.
                let met = if (*stream).batching {
                    (*stream).count > (*stream).trigger
                } else {
                    (*stream).count >= (*stream).trigger
                };
                if wrote > 0 && met {
                    let waiter = (*stream).recv_wait;
                    (*stream).recv_wait = ptr::null_mut();
                    wake_stream(k, waiter);
                }
                if wrote > 0 || last {
                    return (Step::Done(pdPASS), wrote);
                }
            }
        }
    }
    if wait == 0 || !k.task_context() {
        // @relation(SRS-STATE-003)
        if !k.task_context() && wait != 0 {
            k.asserts_fire();
        }
        return (Step::Done(pdFAIL), 0);
    }
    unsafe {
        // @relation(SRS-BUF-005)
        // One writer per buffer: a second task that would wait while another
        // task already waits runs the assertion hook, as configASSERT does in the reference.
        if !(*stream).send_wait.is_null() && (*stream).send_wait != task {
            k.asserts_fire();
            return (Step::Done(pdFAIL), 0);
        }
        (*stream).send_wait = task;
        (*task).stream = stream;
    }
    let wake = if wait == portMAX_DELAY {
        None
    } else {
        // @relation(SRS-STATE-007)
        Some(k.tick.wrapping_add(wait))
    };
    k.block_current(wake, ptr::null_mut(), false);
    unsafe {
        (*task).stream = stream;
    }
    (Step::Blocked, 0)
}

fn stream_recv_step(
    k: &mut Kernel,
    stream: *mut Stream,
    data: *mut c_void,
    len: usize,
    wait: TickType_t,
) -> (super::queue::Step, usize) {
    use super::queue::Step;
    if stream.is_null() || unsafe { !(*stream).live } {
        return (Step::Done(pdFAIL), 0);
    }
    let task = k.current;
    let mut last = false;
    unsafe {
        if !task.is_null() && (*task).timed_out {
            // @relation(SRS-STATE-007)
            (*task).timed_out = false;
            // @relation(SRS-BUF-003)
            // After the wait ends, the receive reads the bytes stored below the trigger level.
            last = true;
        }
        if (*stream).batching && !task.is_null() && (*task).event_ok && (*task).stream == stream {
            // @relation(IRS-API-004)
            // A batching reader that a send woke checks the stored bytes once and does not wait again.
            (*task).event_ok = false;
            last = true;
        }
        if (*stream).message {
            if (*stream).count >= 4 {
                let mut prefix = [0u8; 4];
                let saved_tail = (*stream).tail;
                let saved_count = (*stream).count;
                stream_read(stream, prefix.as_mut_ptr(), 4);
                let need = u32::from_ne_bytes(prefix) as usize;
                if (*stream).count >= need && need <= len {
                    let got = stream_read(stream, data.cast(), need);
                    let waiter = (*stream).send_wait;
                    (*stream).send_wait = ptr::null_mut();
                    wake_stream(k, waiter);
                    return (Step::Done(pdPASS), got);
                }
                (*stream).tail = saved_tail;
                (*stream).count = saved_count;
            }
        } else if (*stream).count > if (*stream).batching { (*stream).trigger } else { 0 } {
            // @relation(IRS-API-004)
            // A batching buffer reads only when more than the trigger level is stored.
            let got = stream_read(stream, data.cast(), len);
            let waiter = (*stream).send_wait;
            (*stream).send_wait = ptr::null_mut();
            wake_stream(k, waiter);
            return (Step::Done(pdPASS), got);
        }
    }
    if last {
        return (Step::Done(pdFAIL), 0);
    }
    if wait == 0 || !k.task_context() {
        // @relation(SRS-STATE-003)
        if !k.task_context() && wait != 0 {
            k.asserts_fire();
        }
        return (Step::Done(pdFAIL), 0);
    }
    unsafe {
        // @relation(SRS-BUF-005)
        // One reader per buffer: a second task that would wait while another
        // task already waits runs the assertion hook, as configASSERT does in the reference.
        if !(*stream).recv_wait.is_null() && (*stream).recv_wait != task {
            k.asserts_fire();
            return (Step::Done(pdFAIL), 0);
        }
        (*stream).recv_wait = task;
        (*task).stream = stream;
    }
    let wake = if wait == portMAX_DELAY {
        None
    } else {
        // @relation(SRS-STATE-007)
        Some(k.tick.wrapping_add(wait))
    };
    k.block_current(wake, ptr::null_mut(), false);
    unsafe {
        (*task).stream = stream;
    }
    (Step::Blocked, 0)
}

fn blank_event() -> EventGroup {
    EventGroup {
        bits: 0,
        head: [ptr::null_mut(); MAX_PRIO],
        tail: [ptr::null_mut(); MAX_PRIO],
        bmp: 0,
        live: true,
        static_alloc: false,
    }
}

fn blank_stream(message: bool, cap: usize, trigger: usize) -> Stream {
    let trigger = if trigger == 0 { 1 } else { trigger.min(cap.max(1)) };
    Stream {
        buf: ptr::null_mut(),
        cap,
        head: 0,
        tail: 0,
        count: 0,
        trigger,
        message,
        send_wait: ptr::null_mut(),
        recv_wait: ptr::null_mut(),
        batching: false,
        notify_index: 0,
        static_alloc: false,
        owned: ptr::null_mut(),
        live: true,
    }
}

fn blank_timer() -> Timer {
    Timer {
        name: [0; 16],
        period: 0,
        expiry: 0,
        auto: false,
        active: false,
        callback: None,
        id: ptr::null_mut(),
        wake: WakeLink::empty(),
        static_alloc: false,
        live: true,
    }
}

fn copy_name(dst: &mut [u8], name: *const c_char) {
    dst.fill(0);
    if name.is_null() {
        return;
    }
    unsafe {
        for (i, slot) in dst.iter_mut().enumerate().take(15) {
            let byte = *name.add(i) as u8;
            if byte == 0 {
                break;
            }
            *slot = byte;
        }
    }
}

impl Kernel {
    pub(super) fn init_timer_queue(&mut self) {
        let buf = self.timer_storage.as_mut_ptr();
        self.timer_queue.buf = buf;
        self.timer_queue.item_size = core::mem::size_of::<TimerCmd>();
        self.timer_queue.length = configTIMER_QUEUE_LENGTH;
        self.timer_queue.count = 0;
        self.timer_queue.read_i = 0;
        self.timer_queue.write_i = 0;
        self.timer_queue.live = true;
        self.timer_ready = true;
    }

    pub(super) fn ticks_until_timer(&self) -> TickType_t {
        match self.timer_trie.next_tick() {
            None => portMAX_DELAY,
            Some(when) => {
                if when == self.tick {
                    0
                } else {
                    when.wrapping_sub(self.tick)
                }
            }
        }
    }

    fn pop_one_due(&mut self) -> Option<Fire> {
        if self.due_links.is_null() {
            if let Some(when) = self.timer_trie.next_tick() {
                if when == self.tick {
                    self.due_links = self.timer_trie.take(when);
                }
            }
        }
        let link = self.due_links;
        if link.is_null() {
            return None;
        }
        unsafe {
            self.due_links = (*link).next;
            (*link).next = ptr::null_mut();
            let timer = link
                .cast::<u8>()
                .sub(core::mem::offset_of!(Timer, wake))
                .cast::<Timer>();
            if !(*timer).live || !(*timer).active {
                return self.pop_one_due();
            }
            if (*timer).auto {
                (*timer).expiry = self.tick.wrapping_add((*timer).period.max(1));
                (*timer).active = true;
                let _ = self.timer_trie.insert((*timer).expiry, &mut (*timer).wake);
            } else {
                (*timer).active = false;
            }
            Some(Fire {
                callback: (*timer).callback,
                handle: timer.cast(),
                func: None,
                arg: ptr::null_mut(),
                arg2: 0,
            })
        }
    }
}

fn timer_from_handle(handle: TimerHandle_t) -> *mut Timer {
    handle.cast()
}

fn arm(k: &mut Kernel, timer: *mut Timer, period: u32) {
    unsafe {
        if !(*timer).live {
            return;
        }
        k.timer_trie.remove(&mut (*timer).wake);
        (*timer).period = period.max(1);
        (*timer).expiry = k.tick.wrapping_add((*timer).period);
        (*timer).active = true;
        let _ = k.timer_trie.insert((*timer).expiry, &mut (*timer).wake);
    }
}

fn apply_cmd(k: &mut Kernel, cmd: &TimerCmd) -> Option<Fire> {
    let timer = cmd.timer;
    match cmd.kind as BaseType_t {
        tmrCOMMAND_START | tmrCOMMAND_RESET | tmrCOMMAND_START_FROM_ISR | tmrCOMMAND_RESET_FROM_ISR => {
            if !timer.is_null() {
                let period = unsafe { (*timer).period };
                arm(k, timer, period);
            }
            None
        }
        tmrCOMMAND_STOP | tmrCOMMAND_STOP_FROM_ISR => {
            if !timer.is_null() {
                unsafe {
                    k.timer_trie.remove(&mut (*timer).wake);
                    (*timer).active = false;
                }
            }
            None
        }
        tmrCOMMAND_CHANGE_PERIOD | tmrCOMMAND_CHANGE_PERIOD_FROM_ISR => {
            if !timer.is_null() {
                arm(k, timer, cmd.value);
            }
            None
        }
        tmrCOMMAND_DELETE => {
            if !timer.is_null() {
                unsafe {
                    k.timer_trie.remove(&mut (*timer).wake);
                    (*timer).active = false;
                    (*timer).live = false;
                    if !(*timer).static_alloc {
                        k.heap.free(timer.cast());
                    }
                }
            }
            None
        }
        tmrCOMMAND_EXECUTE_CALLBACK => Some(Fire {
            callback: None,
            handle: ptr::null_mut(),
            func: cmd.func,
            arg: cmd.arg,
            arg2: cmd.arg2,
        }),
        _ => None,
    }
}

/// Body of the timer service task. Callbacks run here, after the kernel borrow ends.
pub(super) fn timer_task_once() {
    let wait = super::run::with_kernel(|k| k.ticks_until_timer());
    let mut cmd = TimerCmd {
        kind: 0,
        timer: ptr::null_mut(),
        value: 0,
        func: None,
        arg: ptr::null_mut(),
        arg2: 0,
    };
    let got = super::run::with_kernel(|k| {
        let queue = core::ptr::addr_of_mut!(k.timer_queue);
        super::queue::queue_recv_step(k, queue, (&mut cmd as *mut TimerCmd).cast(), wait, false)
    });
    super::run::flush_assert();
    match got {
        super::queue::Step::Blocked => {
            super::run::reschedule();
            return;
        }
        super::queue::Step::Done(code) => {
            if code == pdPASS {
                let fire = super::run::with_kernel(|k| apply_cmd(k, &cmd));
                run_fire(fire);
            }
        }
    }
    loop {
        let fire = super::run::with_kernel(Kernel::pop_one_due);
        if fire.is_none() {
            break;
        }
        run_fire(fire);
    }
    super::run::reschedule();
}

fn run_fire(fire: Option<Fire>) {
    if let Some(fire) = fire {
        if let Some(cb) = fire.callback {
            cb(fire.handle);
        }
        if let Some(func) = fire.func {
            func(fire.arg, fire.arg2);
        }
    }
}

fn place_event(raw: *mut EventGroup, static_alloc: bool) -> EventGroupHandle_t {
    unsafe {
        ptr::write(raw, blank_event());
        (*raw).static_alloc = static_alloc;
    }
    raw.cast()
}

fn place_timer(
    raw: *mut Timer,
    name: *const c_char,
    period: TickType_t,
    auto: BaseType_t,
    id: *mut c_void,
    cb: TimerCallbackFunction_t,
    static_alloc: bool,
) -> TimerHandle_t {
    unsafe {
        ptr::write(raw, blank_timer());
        copy_name(&mut (*raw).name, name);
        (*raw).period = period.max(1);
        (*raw).auto = auto != pdFALSE;
        (*raw).id = id;
        (*raw).callback = cb;
        (*raw).static_alloc = static_alloc;
    }
    raw.cast()
}

/// @relation(SRS-EVT-001)
///
/// Create an event group. The group starts with every application bit clear.
///
/// # Examples
///
/// ```
/// let group = oxide_rtos::xEventGroupCreate();
/// assert!(!group.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xEventGroupCreate() -> EventGroupHandle_t {
    let handle = super::run::with_kernel(|k| {
        let raw = k.heap.alloc(core::mem::size_of::<EventGroup>()).cast::<EventGroup>();
        if raw.is_null() {
            return ptr::null_mut();
        }
        place_event(raw, false)
    });
    super::run::flush_assert();
    if handle.is_null() {
        super::run::malloc_failed();
    }
    handle
}

/// @relation(SRS-EVT-001)
///
/// Create an event group in caller storage.
///
/// # Examples
///
/// ```
/// use oxide_rtos::StaticEventGroup_t;
/// let mut storage = StaticEventGroup_t { bytes: [0; 256] };
/// let group = oxide_rtos::xEventGroupCreateStatic(&mut storage);
/// assert_eq!(group, &mut storage as *mut _ as *mut core::ffi::c_void);
/// ```
#[no_mangle]
pub extern "C" fn xEventGroupCreateStatic(storage: *mut StaticEventGroup_t) -> EventGroupHandle_t {
    if storage.is_null() {
        return ptr::null_mut();
    }
    super::run::with_kernel(|_| place_event(storage.cast(), true))
}

/// @relation(SRS-EVT-002)
///
/// Wait until any or all of `bits` are set.
///
/// # Examples
///
/// ```
/// let group = oxide_rtos::xEventGroupCreate();
/// let got = oxide_rtos::xEventGroupWaitBits(group, 0x1, 0, 0, 0);
/// assert_eq!(got, 0);
/// ```
#[no_mangle]
pub extern "C" fn xEventGroupWaitBits(
    group: EventGroupHandle_t,
    bits: EventBits_t,
    clear: BaseType_t,
    all: BaseType_t,
    wait: TickType_t,
) -> EventBits_t {
    loop {
        let (step, value) =
            super::run::with_kernel(|k| event_wait_step(k, group.cast(), bits, all != pdFALSE, clear != pdFALSE, wait));
        super::run::flush_assert();
        match step {
            super::queue::Step::Done(_) => {
                super::run::reschedule();
                return value;
            }
            super::queue::Step::Blocked => super::run::reschedule(),
        }
    }
}

/// @relation(SRS-EVT-003)
///
/// Set application bits and wake tasks whose wait is satisfied.
///
/// # Examples
///
/// ```
/// let group = oxide_rtos::xEventGroupCreate();
/// assert_eq!(oxide_rtos::xEventGroupSetBits(group, 0x3), 0x3);
/// ```
#[no_mangle]
pub extern "C" fn xEventGroupSetBits(group: EventGroupHandle_t, bits: EventBits_t) -> EventBits_t {
    let value = super::run::with_kernel(|k| {
        let group = group.cast::<EventGroup>();
        if group.is_null() || unsafe { !(*group).live } {
            return 0;
        }
        unsafe {
            (*group).bits |= bits & app_bits();
        }
        wake_matching(k, group);
        unsafe { (*group).bits }
    });
    super::run::flush_assert();
    super::run::reschedule();
    value
}

/// @relation(SRS-EVT-003)
///
/// Set bits from interrupt context. This does not block.
///
/// # Examples
///
/// ```
/// let group = oxide_rtos::xEventGroupCreate();
/// let mut woken = 0;
/// let bits = oxide_rtos::xEventGroupSetBitsFromISR(group, 0x1, &mut woken);
/// assert_eq!(bits, 0x1);
/// ```
#[no_mangle]
pub extern "C" fn xEventGroupSetBitsFromISR(
    group: EventGroupHandle_t,
    bits: EventBits_t,
    woken: *mut BaseType_t,
) -> BaseType_t {
    let (code, higher) = super::run::with_kernel(|k| {
        // @relation(SRS-STATE-004)
        if !k.in_isr {
            k.asserts_fire();
        }
        let group = group.cast::<EventGroup>();
        if group.is_null() {
            return (pdFAIL, false);
        }
        unsafe {
            (*group).bits |= bits & app_bits();
        }
        wake_matching(k, group);
        (pdPASS, k.yield_pending)
    });
    // @relation(SRS-STATE-004)
    super::run::flush_assert();
    if !woken.is_null() && higher {
        unsafe {
            *woken = pdTRUE;
        }
    }
    code
}

/// @relation(SRS-EVT-003)
///
/// Clear application bits and return the value from before the clear.
///
/// # Examples
///
/// ```
/// let group = oxide_rtos::xEventGroupCreate();
/// oxide_rtos::xEventGroupSetBits(group, 0x5);
/// assert_eq!(oxide_rtos::xEventGroupClearBits(group, 0x1), 0x5);
/// ```
#[no_mangle]
pub extern "C" fn xEventGroupClearBits(group: EventGroupHandle_t, bits: EventBits_t) -> EventBits_t {
    super::run::with_kernel(|_| {
        let group = group.cast::<EventGroup>();
        if group.is_null() {
            return 0;
        }
        unsafe {
            let previous = (*group).bits;
            (*group).bits &= !(bits & app_bits());
            previous
        }
    })
}

/// @relation(SRS-EVT-004)
///
/// Set bits, then wait until every bit in `bits` is set. Satisfied bits are cleared.
///
/// # Examples
///
/// ```
/// let group = oxide_rtos::xEventGroupCreate();
/// oxide_rtos::xEventGroupSetBits(group, 0x3);
/// let got = oxide_rtos::xEventGroupSync(group, 0, 0x3, 0);
/// assert_eq!(got & 0x3, 0x3);
/// ```
#[no_mangle]
pub extern "C" fn xEventGroupSync(
    group: EventGroupHandle_t,
    set: EventBits_t,
    bits: EventBits_t,
    wait: TickType_t,
) -> EventBits_t {
    let target = group.cast::<EventGroup>();
    // @relation(SRS-EVT-004)
    // Setting the caller's bits and testing the rendezvous happen in one kernel section,
    // so a peer woken by this set cannot consume the bits before the caller tests them.
    let (step, value) = super::run::with_kernel(|k| {
        if target.is_null() || unsafe { !(*target).live } {
            return (super::queue::Step::Done(pdFAIL), 0);
        }
        let set = set & app_bits();
        let want = bits & app_bits();
        let seen = unsafe {
            let original = (*target).bits;
            (*target).bits |= set;
            original | set
        };
        wake_matching(k, target);
        if want != 0 && seen & want == want {
            unsafe {
                (*target).bits &= !want;
            }
            return (super::queue::Step::Done(pdPASS), seen);
        }
        event_wait_step(k, target, bits, true, true, wait)
    });
    super::run::flush_assert();
    super::run::reschedule();
    match step {
        super::queue::Step::Done(_) => value,
        // The woken or timed-out wait finishes in the ordinary wait loop.
        super::queue::Step::Blocked => xEventGroupWaitBits(group, bits, pdTRUE, pdTRUE, wait),
    }
}

/// @relation(SRS-EVT-001)
///
/// Delete an event group and wake every waiter.
///
/// # Examples
///
/// ```
/// let group = oxide_rtos::xEventGroupCreate();
/// oxide_rtos::vEventGroupDelete(group);
/// ```
#[no_mangle]
pub extern "C" fn vEventGroupDelete(group: EventGroupHandle_t) {
    super::run::with_kernel(|k| {
        let group = group.cast::<EventGroup>();
        if group.is_null() || unsafe { !(*group).live } {
            return;
        }
        unsafe {
            (*group).bits = app_bits();
            (*group).live = false;
        }
        wake_matching(k, group);
        unsafe {
            if !(*group).static_alloc {
                k.heap.free(group.cast());
            }
        }
    });
    super::run::reschedule();
}

/// @relation(SRS-NTF-002)
///
/// Update one notification entry and wake the task when it is waiting on that entry.
///
/// # Examples
///
/// ```
/// let task = oxide_rtos::xTaskCreate(None, c"t".as_ptr(), 256, core::ptr::null_mut(), 1, core::ptr::null_mut());
/// assert_eq!(task, oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xTaskGenericNotify(
    task: TaskHandle_t,
    index: UBaseType_t,
    value: u32,
    action: eNotifyAction,
    previous: *mut u32,
) -> BaseType_t {
    let code = super::run::with_kernel(|k| {
        let Some(index) = notify_index(index) else {
            return pdFAIL;
        };
        let task = k.resolve_task(task);
        if task.is_null() {
            return pdFAIL;
        }
        if !previous.is_null() {
            unsafe {
                *previous = (*task).notify_value[index];
            }
        }
        match notify_step(k, task, index, action, value) {
            super::queue::Step::Done(code) => code,
            super::queue::Step::Blocked => pdFAIL,
        }
    });
    super::run::flush_assert();
    super::run::reschedule();
    code
}

/// @relation(SRS-NTF-002)
///
/// Update a notification from interrupt context. This does not block.
///
/// # Examples
///
/// ```
/// let mut woken = 0;
/// let code = oxide_rtos::xTaskGenericNotifyFromISR(core::ptr::null_mut(), 0, 1, oxide_rtos::eNotifyAction::eIncrement, core::ptr::null_mut(), &mut woken);
/// assert_eq!(code, oxide_rtos::pdFAIL);
/// ```
#[no_mangle]
pub extern "C" fn xTaskGenericNotifyFromISR(
    task: TaskHandle_t,
    index: UBaseType_t,
    value: u32,
    action: eNotifyAction,
    previous: *mut u32,
    woken: *mut BaseType_t,
) -> BaseType_t {
    let (code, higher) = super::run::with_kernel(|k| {
        // @relation(SRS-STATE-004)
        if !k.in_isr {
            k.asserts_fire();
        }
        let Some(index) = notify_index(index) else {
            return (pdFAIL, false);
        };
        let task = task.cast::<Task>();
        if task.is_null() {
            return (pdFAIL, false);
        }
        if !previous.is_null() {
            unsafe {
                *previous = (*task).notify_value[index];
            }
        }
        let code = match notify_step(k, task, index, action, value) {
            super::queue::Step::Done(code) => code,
            super::queue::Step::Blocked => pdFAIL,
        };
        (code, k.yield_pending)
    });
    super::run::flush_assert();
    if !woken.is_null() && higher {
        unsafe {
            *woken = pdTRUE;
        }
    }
    code
}

/// @relation(SRS-NTF-003)
///
/// Clear entry bits, wait until the notification is pending, then clear exit bits.
///
/// # Examples
///
/// ```
/// let mut value = 0;
/// let code = oxide_rtos::xTaskNotifyWait(0, 0, &mut value, 0);
/// assert_eq!(code, oxide_rtos::pdFAIL);
/// ```
#[no_mangle]
pub extern "C" fn xTaskNotifyWait(clear_entry: u32, clear_exit: u32, out: *mut u32, wait: TickType_t) -> BaseType_t {
    xTaskGenericNotifyWait(0, clear_entry, clear_exit, out, wait)
}

/// @relation(SRS-NTF-003)
///
/// Indexed form of [`xTaskNotifyWait`](xTaskNotifyWait).
///
/// # Examples
///
/// ```
/// let code = oxide_rtos::xTaskGenericNotifyWait(0, 0, 0, core::ptr::null_mut(), 0);
/// assert_eq!(code, oxide_rtos::pdFAIL);
/// ```
#[no_mangle]
pub extern "C" fn xTaskGenericNotifyWait(
    index: UBaseType_t,
    clear_entry: u32,
    clear_exit: u32,
    out: *mut u32,
    wait: TickType_t,
) -> BaseType_t {
    let Some(index) = notify_index(index) else {
        super::run::flush_assert();
        return pdFAIL;
    };
    loop {
        let (step, _) =
            super::run::with_kernel(|k| notify_wait_step(k, index, clear_entry, clear_exit, out, wait, false, false));
        super::run::flush_assert();
        match step {
            super::queue::Step::Done(code) => {
                super::run::reschedule();
                return code;
            }
            super::queue::Step::Blocked => super::run::reschedule(),
        }
    }
}

/// @relation(SRS-NTF-004)
///
/// Wait until the notification value is non-zero, then clear it or decrement it.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::ulTaskNotifyTake(1, 0), 0);
/// ```
#[no_mangle]
pub extern "C" fn ulTaskNotifyTake(clear: BaseType_t, wait: TickType_t) -> u32 {
    ulTaskGenericNotifyTake(0, clear, wait)
}

/// @relation(SRS-NTF-004)
///
/// Indexed form of [`ulTaskNotifyTake`](ulTaskNotifyTake).
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::ulTaskGenericNotifyTake(0, 1, 0), 0);
/// ```
#[no_mangle]
pub extern "C" fn ulTaskGenericNotifyTake(index: UBaseType_t, clear: BaseType_t, wait: TickType_t) -> u32 {
    let Some(index) = notify_index(index) else {
        super::run::flush_assert();
        return 0;
    };
    loop {
        let (step, value) = super::run::with_kernel(|k| {
            notify_wait_step(k, index, 0, 0, ptr::null_mut(), wait, true, clear != pdFALSE)
        });
        super::run::flush_assert();
        match step {
            super::queue::Step::Done(_) => {
                super::run::reschedule();
                return value;
            }
            super::queue::Step::Blocked => super::run::reschedule(),
        }
    }
}

/// @relation(SRS-NTF-005)
///
/// Clear the pending state of one notification entry.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::xTaskNotifyStateClear(core::ptr::null_mut()), oxide_rtos::pdFAIL);
/// ```
#[no_mangle]
pub extern "C" fn xTaskNotifyStateClear(task: TaskHandle_t) -> BaseType_t {
    xTaskGenericNotifyStateClear(task, 0)
}

/// @relation(SRS-NTF-005)
///
/// Indexed form of [`xTaskNotifyStateClear`](xTaskNotifyStateClear).
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::xTaskGenericNotifyStateClear(core::ptr::null_mut(), 0), oxide_rtos::pdFAIL);
/// ```
#[no_mangle]
pub extern "C" fn xTaskGenericNotifyStateClear(task: TaskHandle_t, index: UBaseType_t) -> BaseType_t {
    let code = super::run::with_kernel(|k| {
        let Some(index) = notify_index(index) else {
            return pdFAIL;
        };
        let task = k.resolve_task(task);
        if task.is_null() {
            return pdFAIL;
        }
        unsafe {
            if (*task).notify_state[index] == NOTIFY_PENDING {
                (*task).notify_state[index] = NOTIFY_IDLE;
                pdPASS
            } else {
                pdFAIL
            }
        }
    });
    super::run::flush_assert();
    code
}

/// @relation(SRS-NTF-005)
///
/// Return the notification value, then clear the given bits.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::ulTaskNotifyValueClear(core::ptr::null_mut(), 0), 0);
/// ```
#[no_mangle]
pub extern "C" fn ulTaskNotifyValueClear(task: TaskHandle_t, bits: u32) -> u32 {
    ulTaskGenericNotifyValueClear(task, 0, bits)
}

/// @relation(SRS-NTF-005)
///
/// Indexed form of [`ulTaskNotifyValueClear`](ulTaskNotifyValueClear).
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::ulTaskGenericNotifyValueClear(core::ptr::null_mut(), 0, 1), 0);
/// ```
#[no_mangle]
pub extern "C" fn ulTaskGenericNotifyValueClear(task: TaskHandle_t, index: UBaseType_t, bits: u32) -> u32 {
    let previous = super::run::with_kernel(|k| {
        let Some(index) = notify_index(index) else {
            return 0;
        };
        let task = k.resolve_task(task);
        if task.is_null() {
            return 0;
        }
        unsafe {
            let previous = (*task).notify_value[index];
            (*task).notify_value[index] &= !bits;
            previous
        }
    });
    super::run::flush_assert();
    previous
}

/// @relation(SRS-NTF-002)
///
/// Give a notification by incrementing entry 0.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::xTaskNotifyGive(core::ptr::null_mut()), oxide_rtos::pdFAIL);
/// ```
#[no_mangle]
pub extern "C" fn xTaskNotifyGive(task: TaskHandle_t) -> BaseType_t {
    xTaskGenericNotify(task, 0, 0, eNotifyAction::eIncrement, ptr::null_mut())
}

/// @relation(IRS-API-004)
///
/// Give to one notification entry from interrupt context, for
/// `vTaskNotifyGiveIndexedFromISR`.
///
/// # Examples
///
/// ```
/// let mut woken = 0;
/// oxide_rtos::vTaskGenericNotifyGiveFromISR(core::ptr::null_mut(), 0, &mut woken);
/// ```
#[no_mangle]
pub extern "C" fn vTaskGenericNotifyGiveFromISR(task: TaskHandle_t, index: UBaseType_t, woken: *mut BaseType_t) {
    let _ = xTaskGenericNotifyFromISR(task, index, 0, eNotifyAction::eIncrement, ptr::null_mut(), woken);
}

/// @relation(SRS-NTF-002)
///
/// Give a notification from interrupt context.
///
/// # Examples
///
/// ```
/// let mut woken = 0;
/// oxide_rtos::vTaskNotifyGiveFromISR(core::ptr::null_mut(), &mut woken);
/// ```
#[no_mangle]
pub extern "C" fn vTaskNotifyGiveFromISR(task: TaskHandle_t, woken: *mut BaseType_t) {
    let _ = xTaskGenericNotifyFromISR(task, 0, 0, eNotifyAction::eIncrement, ptr::null_mut(), woken);
}

/// @relation(SRS-BUF-001)
///
/// Create a stream buffer. A trigger of 0 becomes 1.
///
/// # Examples
///
/// ```
/// let stream = oxide_rtos::xStreamBufferCreate(16, 1);
/// assert!(!stream.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferCreate(size: usize, trigger: usize) -> StreamBufferHandle_t {
    create_stream(size, trigger, false)
}

/// @relation(SRS-BUF-001)
///
/// Create a stream buffer in caller storage.
///
/// # Examples
///
/// ```
/// use oxide_rtos::StaticStreamBuffer_t;
/// let mut storage = StaticStreamBuffer_t { bytes: [0; 256] };
/// let mut bytes = [0u8; 16];
/// let stream = oxide_rtos::xStreamBufferCreateStatic(16, 1, bytes.as_mut_ptr(), &mut storage);
/// assert!(!stream.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferCreateStatic(
    size: usize,
    trigger: usize,
    storage: *mut u8,
    object: *mut StaticStreamBuffer_t,
) -> StreamBufferHandle_t {
    if storage.is_null() || object.is_null() || size == 0 {
        return ptr::null_mut();
    }
    super::run::with_kernel(|_| {
        let raw = object.cast::<Stream>();
        unsafe {
            ptr::write(raw, blank_stream(false, size, trigger));
            (*raw).buf = storage;
            (*raw).static_alloc = true;
        }
        raw.cast()
    })
}

/// @relation(SRS-BUF-006)
///
/// Create a message buffer. Each message is stored with a length prefix.
///
/// # Examples
///
/// ```
/// let message = oxide_rtos::xMessageBufferCreate(32);
/// assert!(!message.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xMessageBufferCreate(size: usize) -> MessageBufferHandle_t {
    create_stream(size, 1, true)
}

fn create_stream(size: usize, trigger: usize, message: bool) -> StreamBufferHandle_t {
    let handle: StreamBufferHandle_t = super::run::with_kernel(|k| {
        if size == 0 {
            return ptr::null_mut();
        }
        let raw = k.heap.alloc(core::mem::size_of::<Stream>()).cast::<Stream>();
        let buf = k.heap.alloc(size);
        if raw.is_null() || buf.is_null() {
            if !raw.is_null() {
                k.heap.free(raw.cast());
            }
            if !buf.is_null() {
                k.heap.free(buf);
            }
            return ptr::null_mut();
        }
        unsafe {
            ptr::write(raw, blank_stream(message, size, trigger));
            (*raw).buf = buf.cast();
            (*raw).owned = buf.cast();
        }
        raw.cast()
    });
    if handle.is_null() {
        super::run::malloc_failed();
    }
    handle
}

/// @relation(SRS-BUF-002)
///
/// Copy bytes into a stream buffer. One writer may use the buffer.
///
/// # Examples
///
/// ```
/// let stream = oxide_rtos::xStreamBufferCreate(8, 1);
/// let data = [1u8, 2, 3, 4];
/// assert_eq!(oxide_rtos::xStreamBufferSend(stream, data.as_ptr().cast(), 4, 0), 4);
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferSend(
    stream: StreamBufferHandle_t,
    data: *const c_void,
    len: usize,
    wait: TickType_t,
) -> usize {
    // @relation(SRS-BUF-002)
    // A sender woken before the whole request fits blocks again only for the ticks left.
    let start = super::run::with_kernel(|k| k.tick);
    loop {
        let (step, wrote) = super::run::with_kernel(|k| {
            let left = if wait == portMAX_DELAY {
                wait
            } else {
                wait.saturating_sub(k.tick.wrapping_sub(start))
            };
            stream_send_step(k, stream.cast(), data, len, left)
        });
        super::run::flush_assert();
        match step {
            super::queue::Step::Done(_) => {
                super::run::reschedule();
                return wrote;
            }
            super::queue::Step::Blocked => super::run::reschedule(),
        }
    }
}

/// @relation(SRS-BUF-002)
///
/// Send to a stream buffer from interrupt context. This does not block.
///
/// # Examples
///
/// ```
/// let stream = oxide_rtos::xStreamBufferCreate(8, 1);
/// let mut woken = 0;
/// let data = [9u8];
/// assert_eq!(oxide_rtos::xStreamBufferSendFromISR(stream, data.as_ptr().cast(), 1, &mut woken), 1);
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferSendFromISR(
    stream: StreamBufferHandle_t,
    data: *const c_void,
    len: usize,
    woken: *mut BaseType_t,
) -> usize {
    let (wrote, higher) = super::run::with_kernel(|k| {
        // @relation(SRS-STATE-004)
        if !k.in_isr {
            k.asserts_fire();
        }
        let (step, wrote) = stream_send_step(k, stream.cast(), data, len, 0);
        let wrote = match step {
            super::queue::Step::Done(_) => wrote,
            super::queue::Step::Blocked => 0,
        };
        (wrote, k.yield_pending)
    });
    // @relation(SRS-STATE-004)
    super::run::flush_assert();
    if !woken.is_null() && higher {
        unsafe {
            *woken = pdTRUE;
        }
    }
    wrote
}

/// @relation(SRS-BUF-003)
///
/// Copy bytes out of a stream buffer. One reader may use the buffer.
///
/// # Examples
///
/// ```
/// let stream = oxide_rtos::xStreamBufferCreate(8, 1);
/// let data = [4u8, 5];
/// oxide_rtos::xStreamBufferSend(stream, data.as_ptr().cast(), 2, 0);
/// let mut out = [0u8; 2];
/// assert_eq!(oxide_rtos::xStreamBufferReceive(stream, out.as_mut_ptr().cast(), 2, 0), 2);
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferReceive(
    stream: StreamBufferHandle_t,
    data: *mut c_void,
    len: usize,
    wait: TickType_t,
) -> usize {
    loop {
        let (step, got) = super::run::with_kernel(|k| stream_recv_step(k, stream.cast(), data, len, wait));
        super::run::flush_assert();
        match step {
            super::queue::Step::Done(_) => {
                super::run::reschedule();
                return got;
            }
            super::queue::Step::Blocked => super::run::reschedule(),
        }
    }
}

/// @relation(SRS-BUF-003)
///
/// Receive from a stream buffer from interrupt context. This does not block.
///
/// # Examples
///
/// ```
/// let stream = oxide_rtos::xStreamBufferCreate(8, 1);
/// let mut woken = 0;
/// let mut out = [0u8; 1];
/// assert_eq!(oxide_rtos::xStreamBufferReceiveFromISR(stream, out.as_mut_ptr().cast(), 1, &mut woken), 0);
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferReceiveFromISR(
    stream: StreamBufferHandle_t,
    data: *mut c_void,
    len: usize,
    woken: *mut BaseType_t,
) -> usize {
    let (got, higher) = super::run::with_kernel(|k| {
        // @relation(SRS-STATE-004)
        if !k.in_isr {
            k.asserts_fire();
        }
        let (step, got) = stream_recv_step(k, stream.cast(), data, len, 0);
        let got = match step {
            super::queue::Step::Done(_) => got,
            super::queue::Step::Blocked => 0,
        };
        (got, k.yield_pending)
    });
    // @relation(SRS-STATE-004)
    super::run::flush_assert();
    if !woken.is_null() && higher {
        unsafe {
            *woken = pdTRUE;
        }
    }
    got
}

/// @relation(SRS-BUF-006)
///
/// Send one message. The call writes the message only when the length prefix and the bytes fit.
///
/// # Examples
///
/// ```
/// let message = oxide_rtos::xMessageBufferCreate(32);
/// let data = [1u8, 2];
/// assert_eq!(oxide_rtos::xMessageBufferSend(message, data.as_ptr().cast(), 2, 0), 2);
/// ```
#[no_mangle]
pub extern "C" fn xMessageBufferSend(
    message: MessageBufferHandle_t,
    data: *const c_void,
    len: usize,
    wait: TickType_t,
) -> usize {
    xStreamBufferSend(message.cast(), data, len, wait)
}

/// @relation(SRS-BUF-006)
///
/// Receive one message.
///
/// # Examples
///
/// ```
/// let message = oxide_rtos::xMessageBufferCreate(32);
/// let data = [7u8];
/// oxide_rtos::xMessageBufferSend(message, data.as_ptr().cast(), 1, 0);
/// let mut out = [0u8; 4];
/// assert_eq!(oxide_rtos::xMessageBufferReceive(message, out.as_mut_ptr().cast(), 4, 0), 1);
/// ```
#[no_mangle]
pub extern "C" fn xMessageBufferReceive(
    message: MessageBufferHandle_t,
    data: *mut c_void,
    len: usize,
    wait: TickType_t,
) -> usize {
    xStreamBufferReceive(message.cast(), data, len, wait)
}

/// @relation(SRS-BUF-004)
///
/// Return the trigger level. A request of 0 was stored as 1.
///
/// # Examples
///
/// ```
/// let stream = oxide_rtos::xStreamBufferCreate(8, 0);
/// assert_eq!(oxide_rtos::xStreamBufferSetTriggerLevel(stream, 2), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferSetTriggerLevel(stream: StreamBufferHandle_t, trigger: usize) -> BaseType_t {
    super::run::with_kernel(|_| {
        let stream = stream.cast::<Stream>();
        if stream.is_null() {
            return pdFAIL;
        }
        unsafe {
            if trigger > (*stream).cap {
                return pdFAIL;
            }
            (*stream).trigger = if trigger == 0 { 1 } else { trigger };
        }
        pdPASS
    })
}

/// @relation(SRS-BUF-005)
///
/// Return the number of bytes stored in the buffer.
///
/// # Examples
///
/// ```
/// let stream = oxide_rtos::xStreamBufferCreate(8, 1);
/// assert_eq!(oxide_rtos::xStreamBufferBytesAvailable(stream), 0);
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferBytesAvailable(stream: StreamBufferHandle_t) -> usize {
    super::run::with_kernel(|_| {
        let stream = stream.cast::<Stream>();
        if stream.is_null() {
            0
        } else {
            unsafe { (*stream).count }
        }
    })
}

/// @relation(SRS-BUF-001)
///
/// Delete a stream or message buffer.
///
/// # Examples
///
/// ```
/// let stream = oxide_rtos::xStreamBufferCreate(8, 1);
/// oxide_rtos::vStreamBufferDelete(stream);
/// ```
#[no_mangle]
pub extern "C" fn vStreamBufferDelete(stream: StreamBufferHandle_t) {
    super::run::with_kernel(|k| {
        let stream = stream.cast::<Stream>();
        if stream.is_null() || unsafe { !(*stream).live } {
            return;
        }
        unsafe {
            (*stream).live = false;
            if !(*stream).static_alloc {
                if !(*stream).owned.is_null() {
                    k.heap.free((*stream).owned.cast());
                }
                k.heap.free(stream.cast());
            }
        }
    });
}

/// @relation(SRS-TMR-001)
///
/// Create a software timer. The timer is dormant until a start command is processed.
///
/// # Examples
///
/// ```
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let timer = oxide_rtos::xTimerCreate(c"t".as_ptr(), 10, 0, core::ptr::null_mut(), Some(cb));
/// assert!(!timer.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xTimerCreate(
    name: *const c_char,
    period: TickType_t,
    auto: BaseType_t,
    id: *mut c_void,
    callback: TimerCallbackFunction_t,
) -> TimerHandle_t {
    let handle = super::run::with_kernel(|k| {
        let raw = k.heap.alloc(core::mem::size_of::<Timer>()).cast::<Timer>();
        if raw.is_null() {
            return ptr::null_mut();
        }
        place_timer(raw, name, period, auto, id, callback, false)
    });
    if handle.is_null() {
        super::run::malloc_failed();
    }
    handle
}

/// @relation(SRS-TMR-001)
///
/// Create a software timer in caller storage.
///
/// # Examples
///
/// ```
/// use oxide_rtos::StaticTimer_t;
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let mut storage = StaticTimer_t { bytes: [0; 256] };
/// let timer = oxide_rtos::xTimerCreateStatic(c"t".as_ptr(), 10, 1, core::ptr::null_mut(), Some(cb), &mut storage);
/// assert!(!timer.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xTimerCreateStatic(
    name: *const c_char,
    period: TickType_t,
    auto: BaseType_t,
    id: *mut c_void,
    callback: TimerCallbackFunction_t,
    storage: *mut StaticTimer_t,
) -> TimerHandle_t {
    if storage.is_null() {
        return ptr::null_mut();
    }
    super::run::with_kernel(|_| place_timer(storage.cast(), name, period, auto, id, callback, true))
}

/// @relation(SRS-TMR-003)
///
/// Queue a command to the timer service task.
///
/// # Examples
///
/// ```
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let timer = oxide_rtos::xTimerCreate(c"t".as_ptr(), 5, 0, core::ptr::null_mut(), Some(cb));
/// let code = oxide_rtos::xTimerGenericCommand(timer, oxide_rtos::tmrCOMMAND_START, 0, core::ptr::null_mut(), 0);
/// assert_eq!(code, oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xTimerGenericCommand(
    timer: TimerHandle_t,
    command: BaseType_t,
    value: TickType_t,
    woken: *mut BaseType_t,
    wait: TickType_t,
) -> BaseType_t {
    loop {
        let (step_blocked, code, higher) = super::run::with_kernel(|k| {
            let from_isr = command >= tmrCOMMAND_START_FROM_ISR;
            // @relation(SRS-STATE-004)
            if from_isr && !k.in_isr {
                k.asserts_fire();
            }
            let cmd = TimerCmd {
                kind: command as u32,
                timer: timer_from_handle(timer),
                value,
                func: None,
                arg: ptr::null_mut(),
                arg2: 0,
            };
            let queue = core::ptr::addr_of_mut!(k.timer_queue);
            // The reference sends without waiting unless the scheduler is running.
            let wait = if from_isr || !k.running || k.suspend != 0 {
                0
            } else {
                wait
            };
            match super::queue::queue_send_step(k, queue, (&cmd as *const TimerCmd).cast(), wait, queueSEND_TO_BACK) {
                super::queue::Step::Done(code) => (false, code, k.yield_pending),
                super::queue::Step::Blocked => (true, pdFAIL, false),
            }
        });
        super::run::flush_assert();
        if step_blocked {
            super::run::reschedule();
            continue;
        }
        if !woken.is_null() && higher {
            unsafe {
                *woken = pdTRUE;
            }
        }
        super::run::reschedule();
        return code;
    }
}

/// @relation(SRS-TMR-004)
/// @relation(LLR-TMR-003-01)
///
/// Queue a start command. The call waits for queue space only while the scheduler is running.
///
/// # Examples
///
/// ```
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let timer = oxide_rtos::xTimerCreate(c"t".as_ptr(), 5, 0, core::ptr::null_mut(), Some(cb));
/// assert_eq!(oxide_rtos::xTimerStart(timer, 0), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xTimerStart(timer: TimerHandle_t, wait: TickType_t) -> BaseType_t {
    xTimerGenericCommand(timer, tmrCOMMAND_START, 0, ptr::null_mut(), wait)
}

/// @relation(SRS-TMR-004)
/// @relation(LLR-TMR-003-02)
///
/// Queue a stop command.
///
/// # Examples
///
/// ```
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let timer = oxide_rtos::xTimerCreate(c"t".as_ptr(), 5, 0, core::ptr::null_mut(), Some(cb));
/// assert_eq!(oxide_rtos::xTimerStop(timer, 0), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xTimerStop(timer: TimerHandle_t, wait: TickType_t) -> BaseType_t {
    xTimerGenericCommand(timer, tmrCOMMAND_STOP, 0, ptr::null_mut(), wait)
}

/// @relation(SRS-TMR-004)
/// @relation(LLR-TMR-003-03)
///
/// Queue a reset command. The expiry is relative to when the timer task processes it.
///
/// # Examples
///
/// ```
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let timer = oxide_rtos::xTimerCreate(c"t".as_ptr(), 5, 0, core::ptr::null_mut(), Some(cb));
/// assert_eq!(oxide_rtos::xTimerReset(timer, 0), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xTimerReset(timer: TimerHandle_t, wait: TickType_t) -> BaseType_t {
    xTimerGenericCommand(timer, tmrCOMMAND_RESET, 0, ptr::null_mut(), wait)
}

/// @relation(SRS-TMR-004)
/// @relation(LLR-TMR-003-04)
///
/// Queue a period change. The value is the new period in ticks.
///
/// # Examples
///
/// ```
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let timer = oxide_rtos::xTimerCreate(c"t".as_ptr(), 5, 0, core::ptr::null_mut(), Some(cb));
/// assert_eq!(oxide_rtos::xTimerChangePeriod(timer, 8, 0), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xTimerChangePeriod(timer: TimerHandle_t, period: TickType_t, wait: TickType_t) -> BaseType_t {
    xTimerGenericCommand(timer, tmrCOMMAND_CHANGE_PERIOD, period, ptr::null_mut(), wait)
}

/// @relation(SRS-TMR-004)
/// @relation(LLR-TMR-003-05)
///
/// Queue a delete command.
///
/// # Examples
///
/// ```
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let timer = oxide_rtos::xTimerCreate(c"t".as_ptr(), 5, 0, core::ptr::null_mut(), Some(cb));
/// assert_eq!(oxide_rtos::xTimerDelete(timer, 0), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xTimerDelete(timer: TimerHandle_t, wait: TickType_t) -> BaseType_t {
    xTimerGenericCommand(timer, tmrCOMMAND_DELETE, 0, ptr::null_mut(), wait)
}

/// @relation(SRS-TMR-005)
///
/// Queue a function to run in the timer service task.
///
/// # Examples
///
/// ```
/// extern "C" fn job(_arg: *mut core::ffi::c_void, _n: u32) {}
/// assert_eq!(oxide_rtos::xTimerPendFunctionCall(Some(job), core::ptr::null_mut(), 0, 0), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xTimerPendFunctionCall(
    func: PendedFunction_t,
    arg: *mut c_void,
    arg2: u32,
    wait: TickType_t,
) -> BaseType_t {
    loop {
        let (blocked, code) = super::run::with_kernel(|k| {
            let cmd = TimerCmd {
                kind: tmrCOMMAND_EXECUTE_CALLBACK as u32,
                timer: ptr::null_mut(),
                value: 0,
                func,
                arg,
                arg2,
            };
            let queue = core::ptr::addr_of_mut!(k.timer_queue);
            match super::queue::queue_send_step(k, queue, (&cmd as *const TimerCmd).cast(), wait, queueSEND_TO_BACK) {
                super::queue::Step::Done(code) => (false, code),
                super::queue::Step::Blocked => (true, pdFAIL),
            }
        });
        if blocked {
            super::run::reschedule();
            continue;
        }
        super::run::reschedule();
        return code;
    }
}

/// @relation(SRS-TMR-002)
///
/// Return whether the timer is active. The value is read from the timer object.
///
/// # Examples
///
/// ```
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let timer = oxide_rtos::xTimerCreate(c"t".as_ptr(), 5, 0, core::ptr::null_mut(), Some(cb));
/// assert_eq!(oxide_rtos::xTimerIsTimerActive(timer), oxide_rtos::pdFALSE);
/// ```
#[no_mangle]
pub extern "C" fn xTimerIsTimerActive(timer: TimerHandle_t) -> BaseType_t {
    let timer = timer_from_handle(timer);
    if timer.is_null() || unsafe { !(*timer).active } {
        pdFALSE
    } else {
        pdTRUE
    }
}

/// @relation(SRS-TMR-006)
///
/// Entry used by the kernel for the timer service task.
///
/// # Examples
///
/// ```
/// let state = oxide_rtos::xTaskGetSchedulerState();
/// assert_eq!(state, oxide_rtos::taskSCHEDULER_NOT_STARTED);
/// ```
#[no_mangle]
pub extern "C" fn oxide_timer_task(_arg: *mut c_void) {
    loop {
        timer_task_once();
    }
}

/// @relation(IRS-API-004)
///
/// Queue a timer command from a task. This is the task form the reference
/// `xTimerGenericCommand` selects for a command below `tmrFIRST_FROM_ISR_COMMAND`.
///
/// # Examples
///
/// ```
/// let code = oxide_rtos::xTimerGenericCommandFromTask(
///     core::ptr::null_mut(), oxide_rtos::tmrCOMMAND_STOP, 0, core::ptr::null_mut(), 0);
/// let _ = code;
/// ```
#[no_mangle]
pub extern "C" fn xTimerGenericCommandFromTask(
    timer: TimerHandle_t,
    command: BaseType_t,
    value: TickType_t,
    woken: *mut BaseType_t,
    wait: TickType_t,
) -> BaseType_t {
    xTimerGenericCommand(timer, command, value, woken, wait)
}

/// @relation(IRS-API-004)
///
/// Queue a timer command from an interrupt. This does not block.
///
/// # Examples
///
/// ```
/// oxide_rtos::set_asserts(false);
/// let mut woken = 0;
/// let _ = oxide_rtos::xTimerGenericCommandFromISR(
///     core::ptr::null_mut(), oxide_rtos::tmrCOMMAND_STOP_FROM_ISR, 0, &mut woken, 0);
/// ```
#[no_mangle]
pub extern "C" fn xTimerGenericCommandFromISR(
    timer: TimerHandle_t,
    command: BaseType_t,
    value: TickType_t,
    woken: *mut BaseType_t,
    _wait: TickType_t,
) -> BaseType_t {
    xTimerGenericCommand(timer, command, value, woken, 0)
}

/// @relation(IRS-API-004)
///
/// Queue a function for the timer service task from an interrupt. This does not
/// block, and it reports through `woken` when the timer task is readied above
/// the interrupted task.
///
/// # Examples
///
/// ```
/// extern "C" fn later(_arg: *mut core::ffi::c_void, _value: u32) {}
/// oxide_rtos::set_asserts(false);
/// let mut woken = 0;
/// let _ = oxide_rtos::xTimerPendFunctionCallFromISR(Some(later), core::ptr::null_mut(), 0, &mut woken);
/// ```
#[no_mangle]
pub extern "C" fn xTimerPendFunctionCallFromISR(
    func: PendedFunction_t,
    arg: *mut c_void,
    arg2: u32,
    woken: *mut BaseType_t,
) -> BaseType_t {
    let (code, higher) = super::run::with_kernel(|k| {
        // @relation(SRS-STATE-004)
        if !k.in_isr {
            k.asserts_fire();
            return (pdFAIL, false);
        }
        let cmd = TimerCmd {
            kind: tmrCOMMAND_EXECUTE_CALLBACK as u32,
            timer: ptr::null_mut(),
            value: 0,
            func,
            arg,
            arg2,
        };
        let queue = core::ptr::addr_of_mut!(k.timer_queue);
        match super::queue::queue_send_step(k, queue, (&cmd as *const TimerCmd).cast(), 0, queueSEND_TO_BACK) {
            super::queue::Step::Done(code) => (code, k.yield_pending),
            super::queue::Step::Blocked => (pdFAIL, false),
        }
    });
    super::run::flush_assert();
    if !woken.is_null() && higher {
        unsafe { *woken = pdTRUE };
    }
    code
}

fn timer_read<T>(handle: TimerHandle_t, empty: T, read: impl FnOnce(&mut Timer) -> T) -> T {
    let timer = timer_from_handle(handle);
    let value = super::run::with_kernel(|k| {
        if timer.is_null() || unsafe { !(*timer).live } {
            k.asserts_fire();
            None
        } else {
            Some(read(unsafe { &mut *timer }))
        }
    });
    super::run::flush_assert();
    value.unwrap_or(empty)
}

/// @relation(IRS-API-004)
///
/// Return the name the timer was created with.
///
/// # Examples
///
/// ```
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let timer = oxide_rtos::xTimerCreate(c"blink".as_ptr(), 10, 0, core::ptr::null_mut(), Some(cb));
/// let name = unsafe { core::ffi::CStr::from_ptr(oxide_rtos::pcTimerGetName(timer)) };
/// assert_eq!(name.to_bytes(), b"blink");
/// ```
#[no_mangle]
pub extern "C" fn pcTimerGetName(timer: TimerHandle_t) -> *const c_char {
    timer_read(timer, ptr::null(), |t| t.name.as_ptr().cast())
}

/// @relation(IRS-API-004)
///
/// Return the identifier stored in the timer.
///
/// # Examples
///
/// ```
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let timer = oxide_rtos::xTimerCreate(c"t".as_ptr(), 10, 0, 7 as *mut _, Some(cb));
/// assert_eq!(oxide_rtos::pvTimerGetTimerID(timer) as usize, 7);
/// ```
#[no_mangle]
pub extern "C" fn pvTimerGetTimerID(timer: TimerHandle_t) -> *mut c_void {
    timer_read(timer, ptr::null_mut(), |t| t.id)
}

/// @relation(IRS-API-004)
///
/// Replace the identifier stored in the timer.
///
/// # Examples
///
/// ```
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let timer = oxide_rtos::xTimerCreate(c"t".as_ptr(), 10, 0, core::ptr::null_mut(), Some(cb));
/// oxide_rtos::vTimerSetTimerID(timer, 9 as *mut _);
/// assert_eq!(oxide_rtos::pvTimerGetTimerID(timer) as usize, 9);
/// ```
#[no_mangle]
pub extern "C" fn vTimerSetTimerID(timer: TimerHandle_t, id: *mut c_void) {
    timer_read(timer, (), |t| t.id = id);
}

/// @relation(IRS-API-004)
///
/// Return the timer period in ticks.
///
/// # Examples
///
/// ```
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let timer = oxide_rtos::xTimerCreate(c"t".as_ptr(), 10, 0, core::ptr::null_mut(), Some(cb));
/// assert_eq!(oxide_rtos::xTimerGetPeriod(timer), 10);
/// ```
#[no_mangle]
pub extern "C" fn xTimerGetPeriod(timer: TimerHandle_t) -> TickType_t {
    timer_read(timer, 0, |t| t.period)
}

/// @relation(IRS-API-004)
///
/// Return the tick at which the timer next expires. The value is the last one
/// set when the timer is not active.
///
/// # Examples
///
/// ```
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let timer = oxide_rtos::xTimerCreate(c"t".as_ptr(), 10, 0, core::ptr::null_mut(), Some(cb));
/// let _ = oxide_rtos::xTimerGetExpiryTime(timer);
/// ```
#[no_mangle]
pub extern "C" fn xTimerGetExpiryTime(timer: TimerHandle_t) -> TickType_t {
    timer_read(timer, 0, |t| t.expiry)
}

/// @relation(IRS-API-004)
///
/// Return `pdTRUE` for an auto-reload timer and `pdFALSE` for a one-shot timer.
///
/// # Examples
///
/// ```
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let timer = oxide_rtos::xTimerCreate(c"t".as_ptr(), 10, 1, core::ptr::null_mut(), Some(cb));
/// assert_eq!(oxide_rtos::xTimerGetReloadMode(timer), oxide_rtos::pdTRUE);
/// ```
#[no_mangle]
pub extern "C" fn xTimerGetReloadMode(timer: TimerHandle_t) -> BaseType_t {
    timer_read(timer, pdFALSE, |t| if t.auto { pdTRUE } else { pdFALSE })
}

/// @relation(IRS-API-004)
///
/// The unsigned form of [`xTimerGetReloadMode`].
///
/// # Examples
///
/// ```
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let timer = oxide_rtos::xTimerCreate(c"t".as_ptr(), 10, 0, core::ptr::null_mut(), Some(cb));
/// assert_eq!(oxide_rtos::uxTimerGetReloadMode(timer), 0);
/// ```
#[no_mangle]
pub extern "C" fn uxTimerGetReloadMode(timer: TimerHandle_t) -> UBaseType_t {
    xTimerGetReloadMode(timer) as UBaseType_t
}

/// @relation(IRS-API-004)
///
/// Make the timer auto-reload when `auto_reload` is not `pdFALSE`, and one-shot otherwise.
///
/// # Examples
///
/// ```
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let timer = oxide_rtos::xTimerCreate(c"t".as_ptr(), 10, 0, core::ptr::null_mut(), Some(cb));
/// oxide_rtos::vTimerSetReloadMode(timer, oxide_rtos::pdTRUE);
/// assert_eq!(oxide_rtos::xTimerGetReloadMode(timer), oxide_rtos::pdTRUE);
/// ```
#[no_mangle]
pub extern "C" fn vTimerSetReloadMode(timer: TimerHandle_t, auto_reload: BaseType_t) {
    timer_read(timer, (), |t| t.auto = auto_reload != pdFALSE);
}

/// @relation(IRS-API-004)
///
/// Return the caller storage of a timer created with [`xTimerCreateStatic`].
/// A timer created on the heap returns `pdFALSE`.
///
/// # Examples
///
/// ```
/// extern "C" fn cb(_timer: oxide_rtos::TimerHandle_t) {}
/// let mut storage = oxide_rtos::StaticTimer_t { bytes: [0; 256] };
/// let timer = oxide_rtos::xTimerCreateStatic(c"t".as_ptr(), 10, 0, core::ptr::null_mut(), Some(cb), &mut storage);
/// let mut got = core::ptr::null_mut();
/// assert_eq!(oxide_rtos::xTimerGetStaticBuffer(timer, &mut got), oxide_rtos::pdTRUE);
/// assert_eq!(got, &mut storage as *mut _);
/// ```
#[no_mangle]
pub extern "C" fn xTimerGetStaticBuffer(timer: TimerHandle_t, buffer: *mut *mut StaticTimer_t) -> BaseType_t {
    let raw = timer_from_handle(timer);
    timer_read(timer, pdFALSE, |t| {
        if !t.static_alloc || buffer.is_null() {
            return pdFALSE;
        }
        unsafe { *buffer = raw.cast() };
        pdTRUE
    })
}

/// @relation(IRS-API-004)
///
/// Return the timer service task. A call before the scheduler creates that task
/// runs the assertion hook and returns null.
///
/// # Examples
///
/// ```
/// oxide_rtos::set_asserts(false);
/// assert!(oxide_rtos::xTimerGetTimerDaemonTaskHandle().is_null());
/// ```
#[no_mangle]
pub extern "C" fn xTimerGetTimerDaemonTaskHandle() -> TaskHandle_t {
    let task = super::run::with_kernel(|k| {
        if k.timer_task.is_null() {
            k.asserts_fire();
        }
        k.timer_task.cast()
    });
    super::run::flush_assert();
    task
}

/// @relation(IRS-API-004)
///
/// Set bits in an event group named by an untyped pointer, for a function the
/// timer service task runs.
///
/// # Examples
///
/// ```
/// let group = oxide_rtos::xEventGroupCreate();
/// oxide_rtos::vEventGroupSetBitsCallback(group.cast(), 0x4);
/// assert_eq!(oxide_rtos::xEventGroupClearBits(group, 0), 0x4);
/// ```
#[no_mangle]
pub extern "C" fn vEventGroupSetBitsCallback(group: *mut c_void, bits: u32) {
    let _ = xEventGroupSetBits(group.cast(), bits);
}

/// @relation(IRS-API-004)
///
/// Clear bits in an event group named by an untyped pointer, for a function the
/// timer service task runs.
///
/// # Examples
///
/// ```
/// let group = oxide_rtos::xEventGroupCreate();
/// oxide_rtos::xEventGroupSetBits(group, 0x6);
/// oxide_rtos::vEventGroupClearBitsCallback(group.cast(), 0x2);
/// assert_eq!(oxide_rtos::xEventGroupClearBits(group, 0), 0x4);
/// ```
#[no_mangle]
pub extern "C" fn vEventGroupClearBitsCallback(group: *mut c_void, bits: u32) {
    let _ = xEventGroupClearBits(group.cast(), bits);
}

extern "C" fn clear_bits_later(group: *mut c_void, bits: u32) {
    vEventGroupClearBitsCallback(group, bits);
}

/// @relation(IRS-API-004)
///
/// Clear bits from an interrupt by queueing the clear to the timer service
/// task, as the reference does. Returns `pdPASS` when the clear was queued.
///
/// # Examples
///
/// ```
/// oxide_rtos::set_asserts(false);
/// let group = oxide_rtos::xEventGroupCreate();
/// let _ = oxide_rtos::xEventGroupClearBitsFromISR(group, 0x1);
/// ```
#[no_mangle]
pub extern "C" fn xEventGroupClearBitsFromISR(group: EventGroupHandle_t, bits: EventBits_t) -> BaseType_t {
    xTimerPendFunctionCallFromISR(Some(clear_bits_later), group.cast(), bits, ptr::null_mut())
}

/// @relation(IRS-API-004)
///
/// Return the bits of an event group from an interrupt.
///
/// # Examples
///
/// ```
/// let group = oxide_rtos::xEventGroupCreate();
/// oxide_rtos::xEventGroupSetBits(group, 0x3);
/// assert_eq!(oxide_rtos::xEventGroupGetBitsFromISR(group), 0x3);
/// ```
#[no_mangle]
pub extern "C" fn xEventGroupGetBitsFromISR(group: EventGroupHandle_t) -> EventBits_t {
    let group = group.cast::<EventGroup>();
    super::run::with_kernel(|_| {
        if group.is_null() || unsafe { !(*group).live } {
            0
        } else {
            unsafe { (*group).bits }
        }
    })
}

/// @relation(IRS-API-004)
///
/// Return the caller storage of an event group created with
/// [`xEventGroupCreateStatic`]. A group created on the heap returns `pdFALSE`.
///
/// # Examples
///
/// ```
/// let mut storage = oxide_rtos::StaticEventGroup_t { bytes: [0; 256] };
/// let group = oxide_rtos::xEventGroupCreateStatic(&mut storage);
/// let mut got = core::ptr::null_mut();
/// assert_eq!(oxide_rtos::xEventGroupGetStaticBuffer(group, &mut got), oxide_rtos::pdTRUE);
/// ```
#[no_mangle]
pub extern "C" fn xEventGroupGetStaticBuffer(
    group: EventGroupHandle_t,
    buffer: *mut *mut StaticEventGroup_t,
) -> BaseType_t {
    let raw = group.cast::<EventGroup>();
    let code = super::run::with_kernel(|k| {
        if raw.is_null() || buffer.is_null() {
            k.asserts_fire();
            return pdFALSE;
        }
        unsafe {
            if !(*raw).static_alloc {
                return pdFALSE;
            }
            *buffer = raw.cast();
        }
        pdTRUE
    });
    super::run::flush_assert();
    code
}

/// @relation(IRS-API-004)
///
/// Stream buffer kind codes the reference passes to its generic create services.
const SB_MESSAGE: BaseType_t = 1;
const SB_BATCHING: BaseType_t = 2;

fn stream_kind(stream: StreamBufferHandle_t, kind: BaseType_t) -> StreamBufferHandle_t {
    if !stream.is_null() && kind == SB_BATCHING {
        super::run::with_kernel(|_| unsafe { (*stream.cast::<Stream>()).batching = true });
    }
    stream
}

/// @relation(IRS-API-004)
///
/// Create a stream, message, or stream batching buffer on the heap from a
/// reference kind code. This configuration has no completion callbacks, so
/// the callback arguments are ignored, as in the reference.
///
/// # Examples
///
/// ```
/// let stream = oxide_rtos::xStreamBufferGenericCreate(16, 4, 2, None, None);
/// assert!(!stream.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferGenericCreate(
    size: usize,
    trigger: usize,
    kind: BaseType_t,
    _send_done: StreamBufferCallbackFunction_t,
    _receive_done: StreamBufferCallbackFunction_t,
) -> StreamBufferHandle_t {
    let message = kind == SB_MESSAGE;
    stream_kind(create_stream(size, if message { 1 } else { trigger }, message), kind)
}

/// @relation(IRS-API-004)
///
/// Create a stream, message, or stream batching buffer in caller storage from
/// a reference kind code. The callback arguments are ignored, as in the reference.
///
/// # Examples
///
/// ```
/// let mut object = oxide_rtos::StaticStreamBuffer_t { bytes: [0; 256] };
/// let mut storage = [0u8; 16];
/// let message = oxide_rtos::xStreamBufferGenericCreateStatic(16, 0, 1, storage.as_mut_ptr(), &mut object, None, None);
/// assert!(!message.is_null());
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferGenericCreateStatic(
    size: usize,
    trigger: usize,
    kind: BaseType_t,
    storage: *mut u8,
    object: *mut StaticStreamBuffer_t,
    _send_done: StreamBufferCallbackFunction_t,
    _receive_done: StreamBufferCallbackFunction_t,
) -> StreamBufferHandle_t {
    let stream = xStreamBufferCreateStatic(size, trigger, storage, object);
    if !stream.is_null() && kind == SB_MESSAGE {
        super::run::with_kernel(|_| unsafe {
            let raw = stream.cast::<Stream>();
            (*raw).message = true;
            (*raw).trigger = 1;
        });
    }
    stream_kind(stream, kind)
}

fn stream_read_state<T>(stream: StreamBufferHandle_t, empty: T, read: impl FnOnce(&mut Kernel, *mut Stream) -> T) -> T {
    let raw = stream.cast::<Stream>();
    let value = super::run::with_kernel(|k| {
        if raw.is_null() || unsafe { !(*raw).live } {
            k.asserts_fire();
            None
        } else {
            Some(read(k, raw))
        }
    });
    super::run::flush_assert();
    value.unwrap_or(empty)
}

/// @relation(IRS-API-004)
///
/// Return the caller storage of a buffer created in caller storage. A buffer
/// created on the heap returns `pdFALSE`.
///
/// # Examples
///
/// ```
/// let mut object = oxide_rtos::StaticStreamBuffer_t { bytes: [0; 256] };
/// let mut storage = [0u8; 16];
/// let stream = oxide_rtos::xStreamBufferCreateStatic(16, 1, storage.as_mut_ptr(), &mut object);
/// let mut got_storage = core::ptr::null_mut();
/// let mut got_object = core::ptr::null_mut();
/// assert_eq!(oxide_rtos::xStreamBufferGetStaticBuffers(stream, &mut got_storage, &mut got_object), oxide_rtos::pdTRUE);
/// assert_eq!(got_storage, storage.as_mut_ptr());
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferGetStaticBuffers(
    stream: StreamBufferHandle_t,
    storage: *mut *mut u8,
    object: *mut *mut StaticStreamBuffer_t,
) -> BaseType_t {
    stream_read_state(stream, pdFALSE, |k, raw| unsafe {
        if storage.is_null() || object.is_null() {
            k.asserts_fire();
            return pdFALSE;
        }
        if !(*raw).static_alloc {
            return pdFALSE;
        }
        *storage = (*raw).buf;
        *object = raw.cast();
        pdTRUE
    })
}

/// @relation(IRS-API-004)
///
/// Return `pdTRUE` when the buffer holds no bytes.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::xStreamBufferIsEmpty(oxide_rtos::xStreamBufferCreate(8, 1)), oxide_rtos::pdTRUE);
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferIsEmpty(stream: StreamBufferHandle_t) -> BaseType_t {
    stream_read_state(stream, pdFALSE, |_, raw| unsafe {
        if (*raw).count == 0 {
            pdTRUE
        } else {
            pdFALSE
        }
    })
}

/// @relation(IRS-API-004)
///
/// Return `pdTRUE` when the buffer cannot accept another byte, or for a message
/// buffer, when it has no room beyond a message length.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::xStreamBufferIsFull(oxide_rtos::xStreamBufferCreate(8, 1)), oxide_rtos::pdFALSE);
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferIsFull(stream: StreamBufferHandle_t) -> BaseType_t {
    stream_read_state(stream, pdFALSE, |_, raw| {
        let reserve = if unsafe { (*raw).message } { 4 } else { 0 };
        if stream_space(raw) <= reserve {
            pdTRUE
        } else {
            pdFALSE
        }
    })
}

/// @relation(IRS-API-004)
///
/// Return the number of bytes the buffer can still accept.
///
/// # Examples
///
/// ```
/// assert_eq!(oxide_rtos::xStreamBufferSpacesAvailable(oxide_rtos::xStreamBufferCreate(8, 1)), 8);
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferSpacesAvailable(stream: StreamBufferHandle_t) -> usize {
    stream_read_state(stream, 0, |_, raw| stream_space(raw))
}

/// @relation(IRS-API-004)
///
/// Return the length of the next message in a message buffer, or 0 when it
/// holds no message or is a stream buffer.
///
/// # Examples
///
/// ```
/// let message = oxide_rtos::xMessageBufferCreate(32);
/// let data = [1u8, 2, 3];
/// oxide_rtos::xMessageBufferSend(message, data.as_ptr().cast(), 3, 0);
/// assert_eq!(oxide_rtos::xStreamBufferNextMessageLengthBytes(message), 3);
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferNextMessageLengthBytes(stream: StreamBufferHandle_t) -> usize {
    stream_read_state(stream, 0, |_, raw| unsafe {
        if !(*raw).message || (*raw).count < 4 {
            return 0;
        }
        let saved_tail = (*raw).tail;
        let saved_count = (*raw).count;
        let mut prefix = [0u8; 4];
        stream_read(raw, prefix.as_mut_ptr(), 4);
        (*raw).tail = saved_tail;
        (*raw).count = saved_count;
        u32::from_ne_bytes(prefix) as usize
    })
}

fn stream_reset(stream: StreamBufferHandle_t) -> BaseType_t {
    stream_read_state(stream, pdFAIL, |_, raw| unsafe {
        // The reference resets only when no task waits on the buffer.
        if !(*raw).send_wait.is_null() || !(*raw).recv_wait.is_null() {
            return pdFAIL;
        }
        (*raw).head = 0;
        (*raw).tail = 0;
        (*raw).count = 0;
        pdPASS
    })
}

/// @relation(IRS-API-004)
///
/// Empty the buffer, keeping its trigger level. A buffer with a task waiting to
/// send or receive is not reset and returns `pdFAIL`.
///
/// # Examples
///
/// ```
/// let stream = oxide_rtos::xStreamBufferCreate(8, 1);
/// let data = [1u8, 2];
/// oxide_rtos::xStreamBufferSend(stream, data.as_ptr().cast(), 2, 0);
/// assert_eq!(oxide_rtos::xStreamBufferReset(stream), oxide_rtos::pdPASS);
/// assert_eq!(oxide_rtos::xStreamBufferIsEmpty(stream), oxide_rtos::pdTRUE);
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferReset(stream: StreamBufferHandle_t) -> BaseType_t {
    stream_reset(stream)
}

/// @relation(IRS-API-004)
///
/// The interrupt form of [`xStreamBufferReset`].
///
/// # Examples
///
/// ```
/// let stream = oxide_rtos::xStreamBufferCreate(8, 1);
/// assert_eq!(oxide_rtos::xStreamBufferResetFromISR(stream), oxide_rtos::pdPASS);
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferResetFromISR(stream: StreamBufferHandle_t) -> BaseType_t {
    stream_reset(stream)
}

fn stream_completed(stream: StreamBufferHandle_t, woken: *mut BaseType_t, reader: bool) -> BaseType_t {
    let (code, higher) = stream_read_state(stream, (pdFALSE, false), |k, raw| unsafe {
        // @relation(SRS-STATE-004)
        if !k.in_isr {
            k.asserts_fire();
        }
        let slot = if reader {
            &mut (*raw).recv_wait
        } else {
            &mut (*raw).send_wait
        };
        let waiter = *slot;
        if waiter.is_null() {
            return (pdFALSE, false);
        }
        *slot = ptr::null_mut();
        wake_stream(k, waiter);
        (pdTRUE, k.yield_pending)
    });
    if !woken.is_null() && higher {
        unsafe { *woken = pdTRUE };
    }
    code
}

/// @relation(IRS-API-004)
///
/// From an interrupt, wake the task waiting to receive from the buffer, as
/// after a send. Returns `pdTRUE` when a task was waiting.
///
/// # Examples
///
/// ```
/// oxide_rtos::set_asserts(false);
/// let stream = oxide_rtos::xStreamBufferCreate(8, 1);
/// let mut woken = 0;
/// assert_eq!(oxide_rtos::xStreamBufferSendCompletedFromISR(stream, &mut woken), oxide_rtos::pdFALSE);
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferSendCompletedFromISR(
    stream: StreamBufferHandle_t,
    woken: *mut BaseType_t,
) -> BaseType_t {
    stream_completed(stream, woken, true)
}

/// @relation(IRS-API-004)
///
/// From an interrupt, wake the task waiting to send to the buffer, as after a
/// receive. Returns `pdTRUE` when a task was waiting.
///
/// # Examples
///
/// ```
/// oxide_rtos::set_asserts(false);
/// let stream = oxide_rtos::xStreamBufferCreate(8, 1);
/// let mut woken = 0;
/// assert_eq!(oxide_rtos::xStreamBufferReceiveCompletedFromISR(stream, &mut woken), oxide_rtos::pdFALSE);
/// ```
#[no_mangle]
pub extern "C" fn xStreamBufferReceiveCompletedFromISR(
    stream: StreamBufferHandle_t,
    woken: *mut BaseType_t,
) -> BaseType_t {
    stream_completed(stream, woken, false)
}

/// @relation(IRS-API-004)
///
/// Return the notification index recorded for the buffer. It starts at
/// `tskDEFAULT_INDEX_TO_NOTIFY`.
///
/// # Examples
///
/// ```
/// let stream = oxide_rtos::xStreamBufferCreate(8, 1);
/// assert_eq!(oxide_rtos::uxStreamBufferGetStreamBufferNotificationIndex(stream), 0);
/// ```
#[no_mangle]
pub extern "C" fn uxStreamBufferGetStreamBufferNotificationIndex(stream: StreamBufferHandle_t) -> UBaseType_t {
    stream_read_state(stream, 0, |_, raw| unsafe { (*raw).notify_index })
}

/// @relation(IRS-API-004)
///
/// Record a notification index for the buffer. An index outside the
/// notification array runs the assertion hook and is not recorded.
///
/// # Examples
///
/// ```
/// let stream = oxide_rtos::xStreamBufferCreate(8, 1);
/// oxide_rtos::vStreamBufferSetStreamBufferNotificationIndex(stream, 0);
/// ```
#[no_mangle]
pub extern "C" fn vStreamBufferSetStreamBufferNotificationIndex(stream: StreamBufferHandle_t, index: UBaseType_t) {
    stream_read_state(stream, (), |k, raw| unsafe {
        if (index as usize) >= config::configTASK_NOTIFICATION_ARRAY_ENTRIES {
            k.asserts_fire();
            return;
        }
        (*raw).notify_index = index;
    });
}
