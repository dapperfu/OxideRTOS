//! Scheduler core.
//!
//! @relation(SRS-PREC-001)
//!
//! Ready lists and the delay trie keep scheduling work inside the hard-real-time bound
//! where the reference permits an unbounded walk.

mod extra;
mod multicore;
mod qapi;
mod queue;
mod run;

pub use multicore::*;

use crate::config::{
    self, configMAX_PRIORITIES, configMAX_TASK_NAME_LEN, configUSE_PREEMPTION, configUSE_TIMERS, configUSE_TIME_SLICING,
};
use crate::heap::Heap;
use crate::types::*;
use core::ffi::c_void;
use core::ptr;

const MAX_PRIO: usize = configMAX_PRIORITIES;
const TRIE_NODES: usize = 512;
const TRIE_FANOUT: usize = 16;
pub(super) struct WakeLink {
    next: *mut WakeLink,
    prev: *mut WakeLink,
    leaf: u16,
    attached: bool,
}

impl WakeLink {
    const fn empty() -> Self {
        Self {
            next: ptr::null_mut(),
            prev: ptr::null_mut(),
            leaf: 0,
            attached: false,
        }
    }
}

#[derive(Clone, Copy)]
struct TrieNode {
    child: [u16; TRIE_FANOUT],
    head: *mut WakeLink,
    parent: u16,
    nibble: u8,
}

impl TrieNode {
    const fn empty() -> Self {
        Self {
            child: [0; TRIE_FANOUT],
            head: ptr::null_mut(),
            parent: 0,
            nibble: 0,
        }
    }
}

struct Trie {
    nodes: [TrieNode; TRIE_NODES],
    free_head: u16,
}

impl Trie {
    const fn empty() -> Self {
        Self {
            nodes: [TrieNode::empty(); TRIE_NODES],
            free_head: 0,
        }
    }

    fn reset(&mut self) {
        for node in &mut self.nodes {
            *node = TrieNode::empty();
        }
        self.free_head = 1;
        for index in 1..(TRIE_NODES - 1) {
            self.nodes[index].child[0] = (index + 1) as u16;
        }
    }

    fn alloc(&mut self) -> Option<u16> {
        let node = self.free_head;
        if node == 0 {
            return None;
        }
        self.free_head = self.nodes[node as usize].child[0];
        self.nodes[node as usize] = TrieNode::empty();
        Some(node)
    }

    fn insert(&mut self, tick: u32, link: *mut WakeLink) -> bool {
        self.remove(link);
        let mut node: u16 = 0;
        for depth in 0..8 {
            let shift = (7 - depth) * 4;
            let nibble = ((tick >> shift) & 0xF) as usize;
            let mut child = self.nodes[node as usize].child[nibble];
            if child == 0 {
                let Some(fresh) = self.alloc() else {
                    return false;
                };
                self.nodes[fresh as usize].parent = node;
                self.nodes[fresh as usize].nibble = nibble as u8;
                self.nodes[node as usize].child[nibble] = fresh;
                child = fresh;
            }
            node = child;
        }
        // SAFETY: `link` is the wake field of a live task or timer. The leaf list is kernel-owned.
        unsafe {
            (*link).leaf = node;
            (*link).attached = true;
            (*link).prev = ptr::null_mut();
            (*link).next = self.nodes[node as usize].head;
            if !self.nodes[node as usize].head.is_null() {
                (*self.nodes[node as usize].head).prev = link;
            }
            self.nodes[node as usize].head = link;
        }
        true
    }

    fn remove(&mut self, link: *mut WakeLink) {
        if link.is_null() {
            return;
        }
        // SAFETY: a detached link is left unchanged. An attached link belongs to one leaf list.
        unsafe {
            if !(*link).attached {
                return;
            }
            let leaf = (*link).leaf as usize;
            if !(*link).prev.is_null() {
                (*(*link).prev).next = (*link).next;
            } else if leaf < TRIE_NODES && self.nodes[leaf].head == link {
                self.nodes[leaf].head = (*link).next;
            }
            if !(*link).next.is_null() {
                (*(*link).next).prev = (*link).prev;
            }
            (*link).attached = false;
            (*link).next = ptr::null_mut();
            (*link).prev = ptr::null_mut();
        }
    }

    fn take(&mut self, tick: u32) -> *mut WakeLink {
        let mut node: u16 = 0;
        for depth in 0..8 {
            let shift = (7 - depth) * 4;
            let nibble = ((tick >> shift) & 0xF) as usize;
            let child = self.nodes[node as usize].child[nibble];
            if child == 0 {
                return ptr::null_mut();
            }
            node = child;
        }
        let head = self.nodes[node as usize].head;
        self.nodes[node as usize].head = ptr::null_mut();
        let mut link = head;
        while !link.is_null() {
            // SAFETY: links in the leaf were inserted by `insert`.
            unsafe {
                let next = (*link).next;
                (*link).attached = false;
                link = next;
            }
        }
        head
    }

    #[allow(dead_code)]
    fn has_tick(&self, tick: u32) -> bool {
        let mut node: u16 = 0;
        for depth in 0..8 {
            let shift = (7 - depth) * 4;
            let nibble = ((tick >> shift) & 0xF) as usize;
            let child = self.nodes[node as usize].child[nibble];
            if child == 0 {
                return false;
            }
            node = child;
        }
        !self.nodes[node as usize].head.is_null()
    }

    fn next_tick(&self) -> Option<u32> {
        let mut node: u16 = 0;
        let mut tick: u32 = 0;
        for depth in 0..8 {
            let mut found = None;
            for nibble in 0..TRIE_FANOUT {
                if self.nodes[node as usize].child[nibble] != 0 {
                    found = Some(nibble);
                    break;
                }
            }
            let nibble = found?;
            tick |= (nibble as u32) << ((7 - depth) * 4);
            node = self.nodes[node as usize].child[nibble];
        }
        if self.nodes[node as usize].head.is_null() {
            None
        } else {
            Some(tick)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    Ready,
    Running,
    Blocked,
    Suspended,
    Deleted,
}

#[repr(C, align(16))]
struct Task {
    pub name: [u8; configMAX_TASK_NAME_LEN],
    pub entry: TaskFunction_t,
    pub param: *mut c_void,
    pub base_prio: usize,
    pub eff_prio: usize,
    pub ready_prio: usize,
    pub phase: Phase,
    pub on_ready: bool,
    pub indefinite: bool,
    pub on_event: bool,
    pub waiting_notify: bool,
    pub timed_out: bool,
    pub event_ok: bool,
    pub aborted: bool,
    pub booted: bool,
    pub static_alloc: bool,
    pub wake_tick: u32,
    pub wake: WakeLink,
    pub ready_next: *mut Task,
    pub ready_prev: *mut Task,
    pub wait_next: *mut Task,
    pub wait_prev: *mut Task,
    pub wait_q: *mut queue::Queue,
    pub wait_send: bool,
    pub stack: *mut u8,
    pub stack_bytes: usize,
    pub stack_owned: *mut u8,
    pub sp: u64,
    pub mutexes_held: u32,
    pub notify_value: [u32; config::configTASK_NOTIFICATION_ARRAY_ENTRIES],
    pub notify_state: [u8; config::configTASK_NOTIFICATION_ARRAY_ENTRIES],
    pub notify_wait: u8,
    pub event_wait: u32,
    pub event_all: bool,
    pub event_clear: bool,
    pub event_group: *mut extra::EventGroup,
    pub event_got: u32,
    pub stream: *mut extra::Stream,
    pub wait_prio: usize,
    pub on_delay: bool,
    pub all_next: *mut Task,
    pub all_prev: *mut Task,
    pub term_next: *mut Task,
    pub live: bool,
    /// Affinity mask; bit N permits core N. @relation(SRS-MC-003)
    pub affinity: u32,
    /// Core currently running this task, or -1 when not running. @relation(LLR-MC-002-03)
    pub running_core: i8,
    /// When set, this task is not preemptible (SMP preemption disable).
    pub preemption_disable: bool,
}

impl Task {
    fn blank() -> Self {
        Self {
            name: [0; configMAX_TASK_NAME_LEN],
            entry: None,
            param: ptr::null_mut(),
            base_prio: 0,
            eff_prio: 0,
            ready_prio: 0,
            phase: Phase::Ready,
            on_ready: false,
            indefinite: false,
            on_event: false,
            waiting_notify: false,
            timed_out: false,
            event_ok: false,
            aborted: false,
            booted: false,
            static_alloc: false,
            wake_tick: 0,
            wake: WakeLink::empty(),
            ready_next: ptr::null_mut(),
            ready_prev: ptr::null_mut(),
            wait_next: ptr::null_mut(),
            wait_prev: ptr::null_mut(),
            wait_q: ptr::null_mut(),
            wait_send: false,
            stack: ptr::null_mut(),
            stack_bytes: 0,
            stack_owned: ptr::null_mut(),
            sp: 0,
            mutexes_held: 0,
            notify_value: [0; config::configTASK_NOTIFICATION_ARRAY_ENTRIES],
            notify_state: [0; config::configTASK_NOTIFICATION_ARRAY_ENTRIES],
            notify_wait: 0xFF,
            event_wait: 0,
            event_all: false,
            event_clear: false,
            event_group: ptr::null_mut(),
            event_got: 0,
            stream: ptr::null_mut(),
            wait_prio: 0,
            on_delay: false,
            all_next: ptr::null_mut(),
            all_prev: ptr::null_mut(),
            term_next: ptr::null_mut(),
            live: true,
            affinity: config::configTASK_DEFAULT_CORE_AFFINITY,
            running_core: -1,
            preemption_disable: false,
        }
    }
}

struct Kernel {
    pub tick: u32,
    /// Current task on the active core (core 0 when `configNUMBER_OF_CORES == 1`).
    pub current: *mut Task,
    /// Per-core current tasks for SMP. @relation(LLR-MC-002-05)
    pub currents: [*mut Task; multicore::OXIDE_MAX_CORES],
    pub running: bool,
    pub suspend: u32,
    pub yield_pending: bool,
    /// Per-core yield-pending flags for SMP. @relation(SRS-MC-002)
    pub yield_pending_core: [bool; multicore::OXIDE_MAX_CORES],
    pub in_isr: bool,
    // Recorded by the host interrupt simulation. The qualified build has no simulated interrupt.
    #[allow(dead_code)]
    pub isr_task: *mut Task,
    pub crit: u32,
    pub irq_masked: bool,
    pub pended_ticks: u32,
    pub task_count: u32,
    pub registry: *mut Task,
    pub termination: *mut Task,
    pub ready_head: [*mut Task; MAX_PRIO],
    pub ready_tail: [*mut Task; MAX_PRIO],
    pub ready_len: [u16; MAX_PRIO],
    pub ready_bmp: u32,
    pub task_trie: Trie,
    pub timer_trie: Trie,
    pub heap: Heap,
    pub idle: *mut Task,
    /// Per-core idle tasks for SMP. @relation(LLR-MC-002-05)
    pub idles: [*mut Task; multicore::OXIDE_MAX_CORES],
    pub timer_task: *mut Task,
    pub sched_sp: u64,
    pub preempt: bool,
    pub time_slice: bool,
    pub asserts: bool,
    pub pick_steps: u32,
    pub tick_steps: u32,
    #[allow(dead_code)]
    pub in_tick_hook: bool,
    pub delayed_tasks: u32,
    pub tick_hook_due: bool,
    pub due_links: *mut WakeLink,
    pub timer_queue: queue::Queue,
    pub timer_storage: [u8; crate::config::configTIMER_QUEUE_LENGTH * 64],
    pub timer_ready: bool,
}

impl Kernel {
    const fn empty() -> Self {
        Self {
            tick: 0,
            current: ptr::null_mut(),
            currents: [ptr::null_mut(); multicore::OXIDE_MAX_CORES],
            running: false,
            suspend: 0,
            yield_pending: false,
            yield_pending_core: [false; multicore::OXIDE_MAX_CORES],
            in_isr: false,
            isr_task: ptr::null_mut(),
            crit: 0,
            irq_masked: false,
            pended_ticks: 0,
            task_count: 0,
            registry: ptr::null_mut(),
            termination: ptr::null_mut(),
            ready_head: [ptr::null_mut(); MAX_PRIO],
            ready_tail: [ptr::null_mut(); MAX_PRIO],
            ready_len: [0; MAX_PRIO],
            ready_bmp: 0,
            task_trie: Trie::empty(),
            timer_trie: Trie::empty(),
            heap: Heap::empty(),
            idle: ptr::null_mut(),
            idles: [ptr::null_mut(); multicore::OXIDE_MAX_CORES],
            timer_task: ptr::null_mut(),
            sched_sp: 0,
            preempt: configUSE_PREEMPTION != 0,
            time_slice: configUSE_TIME_SLICING != 0,
            asserts: true,
            pick_steps: 0,
            tick_steps: 0,
            in_tick_hook: false,
            delayed_tasks: 0,
            tick_hook_due: false,
            due_links: ptr::null_mut(),
            timer_queue: queue::Queue::blank(),
            timer_storage: [0; crate::config::configTIMER_QUEUE_LENGTH * 64],
            timer_ready: false,
        }
    }

    fn reset(&mut self) {
        *self = Self::empty();
        self.task_trie.reset();
        self.timer_trie.reset();
        self.heap.reset();
        self.preempt = configUSE_PREEMPTION != 0;
        self.time_slice = configUSE_TIME_SLICING != 0;
        self.asserts = true;
        if configUSE_TIMERS != 0 {
            self.init_timer_queue();
        }
    }

    pub(super) fn task_context(&self) -> bool {
        self.running && self.suspend == 0 && !self.in_isr && !self.current.is_null()
    }

    fn clamp_priority(&mut self, priority: usize) -> usize {
        if priority >= MAX_PRIO {
            if self.asserts {
                self.raise_assert();
            }
            MAX_PRIO - 1
        } else {
            priority
        }
    }

    fn raise_assert(&mut self) {
        pend_assert();
    }

    pub(super) fn add_ready(&mut self, task: *mut Task) {
        if task.is_null() {
            return;
        }
        let prio = unsafe { (*task).eff_prio.min(MAX_PRIO - 1) };
        // SAFETY: `task` is a live kernel task record.
        unsafe {
            if (*task).on_ready {
                self.remove_ready(task);
            }
            (*task).ready_prio = prio;
            (*task).ready_next = ptr::null_mut();
            (*task).ready_prev = self.ready_tail[prio];
            if self.ready_tail[prio].is_null() {
                self.ready_head[prio] = task;
            } else {
                (*self.ready_tail[prio]).ready_next = task;
            }
            self.ready_tail[prio] = task;
            (*task).on_ready = true;
            if (*task).phase != Phase::Running {
                (*task).phase = Phase::Ready;
            }
        }
        self.ready_len[prio] = self.ready_len[prio].saturating_add(1);
        self.ready_bmp |= 1 << prio;
    }

    pub(super) fn remove_ready(&mut self, task: *mut Task) {
        if task.is_null() {
            return;
        }
        // SAFETY: removal uses the priority recorded when the task was queued.
        unsafe {
            if !(*task).on_ready {
                return;
            }
            let prio = (*task).ready_prio;
            let prev = (*task).ready_prev;
            let next = (*task).ready_next;
            if prev.is_null() {
                self.ready_head[prio] = next;
            } else {
                (*prev).ready_next = next;
            }
            if next.is_null() {
                self.ready_tail[prio] = prev;
            } else {
                (*next).ready_prev = prev;
            }
            (*task).ready_next = ptr::null_mut();
            (*task).ready_prev = ptr::null_mut();
            (*task).on_ready = false;
        }
        let prio = unsafe { (*task).ready_prio };
        self.ready_len[prio] = self.ready_len[prio].saturating_sub(1);
        if self.ready_len[prio] == 0 {
            self.ready_bmp &= !(1 << prio);
        }
    }

    /// Select the highest-priority affinity-eligible non-running ready task for `core`.
    ///
    /// @relation(SRS-MC-002)
    /// @relation(LLR-MC-002-01)
    /// @relation(LLR-MC-002-02)
    /// @relation(LLR-MC-002-03)
    /// @relation(LLR-MC-002-04)
    fn pick_for_core(&mut self, core: u32) -> *mut Task {
        self.pick_steps = 1;
        if self.ready_bmp == 0 || !multicore::oxide_core_is_valid(core) {
            return ptr::null_mut();
        }
        let mut bmp = self.ready_bmp;
        while bmp != 0 {
            let prio = 31 - bmp.leading_zeros() as usize;
            let mut cursor = self.ready_head[prio];
            let mut scanned = 0u32;
            while !cursor.is_null() {
                self.pick_steps = self.pick_steps.saturating_add(1);
                scanned = scanned.saturating_add(1);
                let eligible = unsafe {
                    let affinity_ok = multicore::oxide_affinity_allows((*cursor).affinity, core)
                        || config::configUSE_CORE_AFFINITY == 0;
                    let not_running_elsewhere =
                        (*cursor).running_core < 0 || (*cursor).running_core as u32 == core;
                    affinity_ok && not_running_elsewhere
                };
                if eligible {
                    return cursor;
                }
                cursor = unsafe { (*cursor).ready_next };
                // Bound: one pass over the priority band.
                if scanned > self.ready_len[prio] as u32 {
                    break;
                }
            }
            bmp &= !(1 << prio);
        }
        ptr::null_mut()
    }

    fn sync_current_from_core(&mut self, core: u32) {
        if multicore::oxide_core_is_valid(core) {
            self.current = self.currents[core as usize];
            // Preserve a yield already requested on this core before sync.
            self.yield_pending = self.yield_pending || self.yield_pending_core[core as usize];
            if !self.idles[core as usize].is_null() {
                self.idle = self.idles[core as usize];
            }
            // Do not sync `sched_sp`: the host switch saves the outer stack there.
        }
    }

    fn store_current_to_core(&mut self, core: u32) {
        if multicore::oxide_core_is_valid(core) {
            self.currents[core as usize] = self.current;
            self.yield_pending_core[core as usize] = self.yield_pending;
            self.idles[core as usize] = self.idle;
            // Do not store `sched_sp`: port::switch updates it after plan returns.
        }
    }

    pub(super) fn request_yield(&mut self) {
        self.yield_pending = true;
        let core = multicore::oxideGetCoreId() as usize;
        if core < multicore::OXIDE_MAX_CORES {
            self.yield_pending_core[core] = true;
        }
    }

    pub(super) fn link_registry(&mut self, task: *mut Task) {
        // SAFETY: `task` is a new record not yet on the registry.
        unsafe {
            (*task).all_prev = ptr::null_mut();
            (*task).all_next = self.registry;
            if !self.registry.is_null() {
                (*self.registry).all_prev = task;
            }
            self.registry = task;
        }
        self.task_count = self.task_count.saturating_add(1);
    }

    fn unlink_registry(&mut self, task: *mut Task) {
        // SAFETY: `task` was linked and is being removed once.
        unsafe {
            if (*task).all_prev.is_null() {
                if self.registry == task {
                    self.registry = (*task).all_next;
                }
            } else {
                (*(*task).all_prev).all_next = (*task).all_next;
            }
            if !(*task).all_next.is_null() {
                (*(*task).all_next).all_prev = (*task).all_prev;
            }
            (*task).all_next = ptr::null_mut();
            (*task).all_prev = ptr::null_mut();
        }
        self.task_count = self.task_count.saturating_sub(1);
    }

    pub(super) fn note_preempt(&mut self, task: *mut Task) {
        if task.is_null() {
            return;
        }
        let this_core = multicore::oxideGetCoreId();
        if !self.current.is_null() {
            let higher = unsafe { (*task).eff_prio > (*self.current).eff_prio };
            if higher && (self.preempt || self.in_isr) && !unsafe { (*self.current).preemption_disable } {
                self.yield_pending = true;
                self.yield_pending_core[this_core as usize] = true;
            }
        }
        // Request a remote reschedule on every other affinity-compatible core.
        // @relation(SRS-MC-005)
        if config::configNUMBER_OF_CORES > 1 {
            let mask = unsafe { (*task).affinity };
            for core in 0..config::configNUMBER_OF_CORES {
                if core == this_core {
                    continue;
                }
                if config::configUSE_CORE_AFFINITY == 0 || multicore::oxide_affinity_allows(mask, core) {
                    let _ = multicore::oxideRequestCoreReschedule(core);
                    self.yield_pending_core[core as usize] = true;
                }
            }
        }
    }

    pub(super) fn wake_task(&mut self, task: *mut Task, from_event: bool) {
        if task.is_null() {
            return;
        }
        unsafe {
            if (*task).on_delay {
                self.delayed_tasks = self.delayed_tasks.saturating_sub(1);
                (*task).on_delay = false;
            }
            self.task_trie.remove(&mut (*task).wake);
        }
        queue::unlink_waiter(self, task);
        extra::clear_event_wait(self, task);
        extra::clear_stream_wait(task);
        unsafe {
            (*task).indefinite = false;
            (*task).on_event = false;
            (*task).waiting_notify = false;
            (*task).event_ok = from_event;
            (*task).timed_out = !from_event && !(*task).aborted;
            if (*task).phase != Phase::Deleted {
                (*task).phase = Phase::Ready;
            }
        }
        self.add_ready(task);
        self.note_preempt(task);
    }

    fn block_current(&mut self, wake: Option<u32>, queue: *mut queue::Queue, send: bool) {
        let task = self.current;
        if task.is_null() {
            return;
        }
        self.remove_ready(task);
        // SAFETY: `task` is the running task.
        unsafe {
            (*task).phase = Phase::Blocked;
            (*task).timed_out = false;
            (*task).event_ok = false;
            (*task).aborted = false;
            (*task).indefinite = wake.is_none();
            (*task).on_event = !queue.is_null();
            (*task).on_delay = false;
        }
        if let Some(when) = wake {
            unsafe {
                (*task).wake_tick = when;
            }
            let link = unsafe { &mut (*task).wake };
            if self.task_trie.insert(when, link) {
                unsafe {
                    (*task).on_delay = true;
                }
                self.delayed_tasks = self.delayed_tasks.saturating_add(1);
            } else {
                self.add_ready(task);
                unsafe {
                    (*task).phase = Phase::Running;
                }
                return;
            }
        }
        if !queue.is_null() {
            queue::add_waiter(self, queue, task, send);
        }
        self.yield_pending = true;
    }

    fn advance_one_tick(&mut self) {
        self.tick_steps = 1;
        self.tick = self.tick.wrapping_add(1);
        let now = self.tick;
        let mut link = self.task_trie.take(now);
        while !link.is_null() {
            let next = unsafe { (*link).next };
            unsafe {
                (*link).next = ptr::null_mut();
            }
            let task = unsafe { link.cast::<u8>().sub(core::mem::offset_of!(Task, wake)).cast::<Task>() };
            self.wake_task(task, false);
            link = next;
        }
        if self.preempt && self.time_slice {
            let current = self.current;
            if !current.is_null() {
                let prio = unsafe { (*current).eff_prio };
                if prio < MAX_PRIO && self.ready_len[prio] > 1 && unsafe { (*current).on_ready } {
                    self.remove_ready(current);
                    self.add_ready(current);
                    self.request_yield();
                }
            }
        }
        self.tick_hook_due = true;
    }
}

pub use extra::*;
pub use qapi::*;
pub use run::*;
