//! Queues, semaphores, and queue sets.
//!
//! @relation(SRS-QUEUE-001)

use super::{Kernel, Task};
use crate::config::configMAX_PRIORITIES;
use crate::types::*;
use core::ffi::c_void;
use core::ptr;

const MAX_PRIO: usize = configMAX_PRIORITIES;
pub(super) const Q_QUEUE: u8 = 0;
#[allow(dead_code)]
pub(super) const Q_BINARY: u8 = 1;
#[allow(dead_code)]
pub(super) const Q_COUNT: u8 = 2;
pub(super) const Q_MUTEX: u8 = 3;
pub(super) const Q_RECURSIVE: u8 = 4;

#[repr(C, align(16))]
pub(super) struct Queue {
    pub buf: *mut u8,
    pub item_size: usize,
    pub length: usize,
    pub read_i: usize,
    pub write_i: usize,
    pub count: usize,
    pub send_head: [*mut Task; MAX_PRIO],
    pub send_tail: [*mut Task; MAX_PRIO],
    pub recv_head: [*mut Task; MAX_PRIO],
    pub recv_tail: [*mut Task; MAX_PRIO],
    pub send_bmp: u32,
    pub recv_bmp: u32,
    pub kind: u8,
    pub holder: *mut Task,
    pub recurse: u32,
    pub static_alloc: bool,
    pub owned_buf: *mut u8,
    pub owned_q: bool,
    pub set: *mut Queue,
    pub set_posted: bool,
    pub is_set: bool,
    pub live: bool,
}

impl Queue {
    pub(super) const fn blank() -> Self {
        Self {
            buf: ptr::null_mut(),
            item_size: 0,
            length: 0,
            read_i: 0,
            write_i: 0,
            count: 0,
            send_head: [ptr::null_mut(); MAX_PRIO],
            send_tail: [ptr::null_mut(); MAX_PRIO],
            recv_head: [ptr::null_mut(); MAX_PRIO],
            recv_tail: [ptr::null_mut(); MAX_PRIO],
            send_bmp: 0,
            recv_bmp: 0,
            kind: Q_QUEUE,
            holder: ptr::null_mut(),
            recurse: 0,
            static_alloc: false,
            owned_buf: ptr::null_mut(),
            owned_q: false,
            set: ptr::null_mut(),
            set_posted: false,
            is_set: false,
            live: true,
        }
    }
}

const _: () = assert!(core::mem::size_of::<Queue>() <= core::mem::size_of::<StaticQueue_t>());

pub(super) fn unlink_waiter(k: &mut Kernel, task: *mut Task) {
    if task.is_null() {
        return;
    }
    let queue = unsafe { (*task).wait_q };
    if queue.is_null() {
        return;
    }
    unsafe {
        let prio = (*task).wait_prio.min(MAX_PRIO - 1);
        let send = (*task).wait_send;
        detach(queue, task, prio, send);
        (*task).wait_q = ptr::null_mut();
        (*task).on_event = false;
    }
    let _ = k;
}

fn detach(queue: *mut Queue, task: *mut Task, prio: usize, send: bool) {
    unsafe {
        let prev = (*task).wait_prev;
        let next = (*task).wait_next;
        let (head, tail, bmp, len_slot) = if send {
            (
                &mut (*queue).send_head[prio],
                &mut (*queue).send_tail[prio],
                &mut (*queue).send_bmp,
                true,
            )
        } else {
            (
                &mut (*queue).recv_head[prio],
                &mut (*queue).recv_tail[prio],
                &mut (*queue).recv_bmp,
                false,
            )
        };
        let _ = len_slot;
        if prev.is_null() {
            *head = next;
        } else {
            (*prev).wait_next = next;
        }
        if next.is_null() {
            *tail = prev;
        } else {
            (*next).wait_prev = prev;
        }
        (*task).wait_next = ptr::null_mut();
        (*task).wait_prev = ptr::null_mut();
        if (*head).is_null() {
            *bmp &= !(1 << prio);
        }
    }
}

pub(super) fn add_waiter(k: &mut Kernel, queue: *mut Queue, task: *mut Task, send: bool) {
    if queue.is_null() || task.is_null() {
        return;
    }
    unlink_waiter(k, task);
    unsafe {
        let prio = (*task).eff_prio.min(MAX_PRIO - 1);
        (*task).wait_prio = prio;
        (*task).wait_send = send;
        (*task).wait_q = queue;
        (*task).on_event = true;
        (*task).wait_next = ptr::null_mut();
        let tail = if send {
            &mut (*queue).send_tail[prio]
        } else {
            &mut (*queue).recv_tail[prio]
        };
        let head = if send {
            &mut (*queue).send_head[prio]
        } else {
            &mut (*queue).recv_head[prio]
        };
        (*task).wait_prev = *tail;
        if (*tail).is_null() {
            *head = task;
        } else {
            (**tail).wait_next = task;
        }
        *tail = task;
        if send {
            (*queue).send_bmp |= 1 << prio;
        } else {
            (*queue).recv_bmp |= 1 << prio;
        }
    }
}

fn pop_highest(queue: *mut Queue, send: bool) -> *mut Task {
    unsafe {
        let bmp = if send { (*queue).send_bmp } else { (*queue).recv_bmp };
        if bmp == 0 {
            return ptr::null_mut();
        }
        let prio = 31 - bmp.leading_zeros() as usize;
        if send {
            (*queue).send_head[prio]
        } else {
            (*queue).recv_head[prio]
        }
    }
}

fn copy_in(queue: *mut Queue, item: *const c_void, to_front: bool) {
    unsafe {
        if (*queue).item_size > 0 && !(*queue).buf.is_null() {
            let slot = if to_front {
                (*queue).read_i = if (*queue).read_i == 0 {
                    (*queue).length - 1
                } else {
                    (*queue).read_i - 1
                };
                (*queue).read_i
            } else {
                let slot = (*queue).write_i;
                (*queue).write_i = ((*queue).write_i + 1) % (*queue).length;
                slot
            };
            if !item.is_null() {
                ptr::copy_nonoverlapping(
                    item.cast::<u8>(),
                    (*queue).buf.add(slot * (*queue).item_size),
                    (*queue).item_size,
                );
            }
        } else if to_front {
            (*queue).read_i = if (*queue).read_i == 0 {
                (*queue).length - 1
            } else {
                (*queue).read_i - 1
            };
        } else {
            (*queue).write_i = ((*queue).write_i + 1) % (*queue).length;
        }
        (*queue).count = (*queue).count.saturating_add(1);
    }
    note_set(queue);
}

fn copy_out(queue: *mut Queue, item: *mut c_void, remove: bool) {
    unsafe {
        if (*queue).count == 0 {
            return;
        }
        if (*queue).item_size > 0 && !item.is_null() && !(*queue).buf.is_null() {
            ptr::copy_nonoverlapping(
                (*queue).buf.add((*queue).read_i * (*queue).item_size),
                item.cast::<u8>(),
                (*queue).item_size,
            );
        }
        if remove {
            (*queue).read_i = ((*queue).read_i + 1) % (*queue).length;
            (*queue).count = (*queue).count.saturating_sub(1);
            if (*queue).count == 0 {
                (*queue).set_posted = false;
            }
        }
    }
}

fn note_set(queue: *mut Queue) {
    unsafe {
        if (*queue).set.is_null() || (*queue).set_posted || (*queue).count == 0 {
            return;
        }
        let set = (*queue).set;
        let handle = queue.cast::<c_void>();
        if (*set).count < (*set).length {
            copy_in(set, (&handle as *const *mut c_void).cast(), false);
            (*queue).set_posted = true;
        }
    }
}

/// @relation(SRS-TIME-005)
///
/// The waiter to ready comes from the priority bitmap, with no walk over tasks.
fn wake_one(k: &mut Kernel, queue: *mut Queue, senders: bool) {
    let task = pop_highest(queue, senders);
    if task.is_null() {
        return;
    }
    unlink_waiter(k, task);
    unsafe {
        (*task).aborted = false;
    }
    k.wake_task(task, true);
}

pub(super) enum Step {
    Done(BaseType_t),
    Blocked,
}

pub(super) fn queue_send_step(
    k: &mut Kernel,
    queue: *mut Queue,
    item: *const c_void,
    wait: TickType_t,
    pos: BaseType_t,
) -> Step {
    if queue.is_null() || unsafe { !(*queue).live } {
        return Step::Done(errQUEUE_FULL);
    }
    unsafe {
        if (*queue).kind == Q_MUTEX || (*queue).kind == Q_RECURSIVE {
            return mutex_give(k, queue);
        }
    }
    let overwrite = pos == queueOVERWRITE;
    let to_front = pos == queueSEND_TO_FRONT;
    unsafe {
        if overwrite && (*queue).length != 1 {
            k.asserts_fire();
            return Step::Done(errQUEUE_FULL);
        }
        if overwrite && (*queue).count == 1 {
            (*queue).count = 0;
            (*queue).set_posted = false;
        }
        if (*queue).count < (*queue).length || overwrite {
            copy_in(queue, item, to_front);
            wake_one(k, queue, false);
            return Step::Done(pdPASS);
        }
    }
    if let Some(done) = aborted_or_timeout(k) {
        return done;
    }
    if wait == 0 || !k.task_context() {
        // @relation(SRS-STATE-003)
        if !k.task_context() && wait != 0 {
            k.asserts_fire();
        }
        return Step::Done(errQUEUE_FULL);
    }
    // @relation(SRS-STATE-007)
    let wake = finite_wake(k, wait);
    k.block_current(wake, queue, true);
    Step::Blocked
}

/// @relation(SRS-STATE-007)
///
/// Return the send timeout result once the wake tick has passed.
fn aborted_or_timeout(k: &mut Kernel) -> Option<Step> {
    let task = k.current;
    if task.is_null() {
        return None;
    }
    unsafe {
        if (*task).aborted {
            (*task).aborted = false;
            return Some(Step::Done(errQUEUE_FULL));
        }
        if (*task).timed_out {
            // @relation(SRS-STATE-007)
            (*task).timed_out = false;
            return Some(Step::Done(errQUEUE_FULL));
        }
    }
    None
}

pub(super) fn queue_recv_step(
    k: &mut Kernel,
    queue: *mut Queue,
    item: *mut c_void,
    wait: TickType_t,
    peek: bool,
) -> Step {
    if queue.is_null() || unsafe { !(*queue).live } {
        return Step::Done(errQUEUE_EMPTY);
    }
    unsafe {
        if (*queue).kind == Q_MUTEX || (*queue).kind == Q_RECURSIVE {
            return mutex_take(k, queue, wait);
        }
        if (*queue).count > 0 {
            copy_out(queue, item, !peek);
            if !peek {
                wake_one(k, queue, true);
            }
            return Step::Done(pdPASS);
        }
    }
    if peek && wait == 0 {
        return Step::Done(errQUEUE_EMPTY);
    }
    if wait == 0 || !k.task_context() {
        // @relation(SRS-STATE-003)
        if !k.task_context() && wait != 0 {
            k.asserts_fire();
        }
        return Step::Done(errQUEUE_EMPTY);
    }
    let task = k.current;
    unsafe {
        if (*task).timed_out {
            // @relation(SRS-STATE-007)
            (*task).timed_out = false;
            return Step::Done(errQUEUE_EMPTY);
        }
        if (*task).aborted {
            (*task).aborted = false;
            return Step::Done(errQUEUE_EMPTY);
        }
    }
    // @relation(SRS-STATE-007)
    let wake = finite_wake(k, wait);
    k.block_current(wake, queue, false);
    Step::Blocked
}

/// @relation(SRS-STATE-007)
///
/// Wake tick for a wait of `wait` ticks from now. `portMAX_DELAY` waits without a wake tick.
fn finite_wake(k: &Kernel, wait: TickType_t) -> Option<u32> {
    if wait == portMAX_DELAY {
        None
    } else {
        // @relation(SRS-STATE-007)
        Some(k.tick.wrapping_add(wait))
    }
}

fn mutex_give(k: &mut Kernel, queue: *mut Queue) -> Step {
    let current = k.current;
    unsafe {
        if (*queue).holder != current || current.is_null() {
            k.asserts_fire();
            return Step::Done(pdFAIL);
        }
        if (*queue).kind == Q_RECURSIVE && (*queue).recurse > 0 {
            (*queue).recurse -= 1;
            return Step::Done(pdPASS);
        }
        (*current).mutexes_held = (*current).mutexes_held.saturating_sub(1);
        // @relation(SRS-TIME-008)
        if (*current).mutexes_held == 0 {
            k.set_effective(current, (*current).base_prio);
        }
        let waiter = pop_highest(queue, false);
        if !waiter.is_null() {
            unlink_waiter(k, waiter);
            (*queue).holder = waiter;
            (*waiter).mutexes_held = (*waiter).mutexes_held.saturating_add(1);
            (*queue).count = 0;
            k.wake_task(waiter, true);
        } else {
            (*queue).holder = ptr::null_mut();
            (*queue).count = 1;
            (*queue).recurse = 0;
            note_set(queue);
        }
    }
    Step::Done(pdPASS)
}

fn mutex_take(k: &mut Kernel, queue: *mut Queue, wait: TickType_t) -> Step {
    let current = k.current;
    if current.is_null() {
        return Step::Done(pdFAIL);
    }
    unsafe {
        if (*queue).holder.is_null() || (*queue).count > 0 && (*queue).holder.is_null() {
            (*queue).holder = current;
            (*queue).count = 0;
            (*queue).recurse = 0;
            (*current).mutexes_held = (*current).mutexes_held.saturating_add(1);
            return Step::Done(pdPASS);
        }
        if (*queue).holder == current {
            if (*current).event_ok {
                (*current).event_ok = false;
                return Step::Done(pdPASS);
            }
            if (*queue).kind == Q_RECURSIVE {
                (*queue).recurse = (*queue).recurse.saturating_add(1);
                return Step::Done(pdPASS);
            }
            k.asserts_fire();
            return Step::Done(pdFAIL);
        }
        if (*current).timed_out {
            // @relation(SRS-STATE-007)
            (*current).timed_out = false;
            k.disinherit_after_timeout(queue);
            return Step::Done(pdFAIL);
        }
        if (*current).aborted {
            (*current).aborted = false;
            k.disinherit_after_timeout(queue);
            return Step::Done(pdFAIL);
        }
    }
    if wait == 0 || !k.task_context() {
        // @relation(SRS-STATE-003)
        if !k.task_context() && wait != 0 {
            k.asserts_fire();
        }
        return Step::Done(pdFAIL);
    }
    unsafe {
        // @relation(SRS-TIME-008)
        k.inherit((*queue).holder, (*current).eff_prio);
    }
    // @relation(SRS-STATE-007)
    let wake = finite_wake(k, wait);
    k.block_current(wake, queue, false);
    Step::Blocked
}

#[allow(dead_code)]
pub(super) fn make_queue(
    _k: &mut Kernel,
    place: *mut Queue,
    storage: *mut u8,
    length: usize,
    item: usize,
    kind: u8,
    static_alloc: bool,
) -> *mut Queue {
    if place.is_null() || length == 0 {
        return ptr::null_mut();
    }
    unsafe {
        ptr::write(place, Queue::blank());
        (*place).buf = storage;
        (*place).item_size = item;
        (*place).length = length;
        (*place).kind = kind;
        (*place).static_alloc = static_alloc;
        (*place).live = true;
        if kind == Q_MUTEX || kind == Q_RECURSIVE || kind == Q_BINARY {
            (*place).count = if kind == Q_BINARY { 0 } else { 1 };
            if kind == Q_BINARY {
                (*place).count = 0;
            }
        }
    }
    place
}

impl Kernel {
    pub(super) fn set_effective(&mut self, task: *mut Task, prio: usize) {
        if task.is_null() {
            return;
        }
        let on = unsafe { (*task).on_ready };
        if on {
            self.remove_ready(task);
        }
        unsafe {
            (*task).eff_prio = prio.min(MAX_PRIO - 1);
        }
        if on {
            self.add_ready(task);
        }
    }

    /// @relation(SRS-TIME-008)
    /// @relation(SRS-SAF-001)
    ///
    /// Raise the mutex holder to the priority of a task that now waits for the mutex.
    pub(super) fn inherit(&mut self, holder: *mut Task, prio: usize) {
        if holder.is_null() {
            return;
        }
        let current_prio = unsafe { (*holder).eff_prio };
        if current_prio >= prio {
            return;
        }
        self.set_effective(holder, prio);
        self.note_preempt(holder);
    }

    /// @relation(SRS-TIME-008)
    ///
    /// After a waiter stops waiting without the mutex, set a holder that holds only this mutex to the higher of
    /// its base priority and the priority of the highest task still waiting, as the reference does after a
    /// timeout.
    pub(super) fn disinherit_after_timeout(&mut self, queue: *mut Queue) {
        let holder = unsafe { (*queue).holder };
        if holder.is_null() || unsafe { (*holder).mutexes_held } != 1 {
            return;
        }
        let waiters = unsafe { (*queue).recv_bmp };
        let highest = if waiters == 0 {
            0
        } else {
            31 - waiters.leading_zeros() as usize
        };
        let target = unsafe { (*holder).base_prio }.max(highest);
        if unsafe { (*holder).eff_prio } != target {
            self.set_effective(holder, target);
        }
    }

    pub(super) fn asserts_fire(&mut self) {
        super::run::pend_assert();
    }
}
