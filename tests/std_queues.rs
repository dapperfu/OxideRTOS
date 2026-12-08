//! Host development checks for the queue requirements.
//!
//! These checks are written from the Software Test Description cases STD-QUEUE-*. They run on the
//! hosted build only. They do not replace the bench procedure and are not qualification evidence.

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use oxide_rtos::{
    eTaskGetState, eTaskState, errQUEUE_EMPTY, errQUEUE_FULL, pdFAIL, pdPASS, portMAX_DELAY, pvPortMalloc,
    queueSEND_TO_BACK, test_lock, uxQueueMessagesWaiting, uxQueueSpacesAvailable, vPortSimulateInterruptEnter,
    vPortSimulateInterruptExit, vQueueDelete, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler, xPortGetFreeHeapSize,
    xQueueAddToSet, xQueueCreate, xQueueCreateSet, xQueueCreateStatic, xQueueGenericSendFromISR, xQueueOverwrite,
    xQueuePeek, xQueueReceive, xQueueReceiveFromISR, xQueueRemoveFromSet, xQueueReset, xQueueSelectFromSet, xQueueSend,
    xQueueSendToBack, xQueueSendToFront, xSemaphoreCreateBinary, xSemaphoreGive, xSemaphoreTake, xTaskCreate,
    xTaskGetTickCount, QueueHandle_t, StaticQueue_t, TaskHandle_t, ASSERT_HITS,
};

/// Values the test application stores for the case under test, in the order it stored them.
static RECORD: [AtomicU32; 32] = [const { AtomicU32::new(0) }; 32];
static RECORDED: AtomicUsize = AtomicUsize::new(0);
static BODY: AtomicUsize = AtomicUsize::new(0);

fn record(value: u32) {
    let slot = RECORDED.fetch_add(1, Ordering::SeqCst);
    RECORD[slot].store(value, Ordering::SeqCst);
}

fn recorded() -> Vec<u32> {
    let count = RECORDED.load(Ordering::SeqCst);
    RECORD[..count].iter().map(|slot| slot.load(Ordering::SeqCst)).collect()
}

fn spawn(entry: extern "C" fn(*mut c_void), label: &core::ffi::CStr, priority: u32) -> TaskHandle_t {
    let mut handle: TaskHandle_t = core::ptr::null_mut();
    let code = xTaskCreate(
        Some(entry),
        label.as_ptr(),
        2048,
        core::ptr::null_mut(),
        priority,
        &mut handle,
    );
    assert_eq!(code, pdPASS);
    handle
}

extern "C" fn body_task(_arg: *mut c_void) {
    // SAFETY: `run_in_task` stored a `fn()` in BODY before it started the scheduler.
    let body: fn() = unsafe { core::mem::transmute::<usize, fn()>(BODY.load(Ordering::SeqCst)) };
    body();
    vTaskEndScheduler();
}

/// Run `body` as the test application task, then return when it ends the scheduler.
fn run_in_task(body: fn()) {
    RECORDED.store(0, Ordering::SeqCst);
    BODY.store(body as usize, Ordering::SeqCst);
    spawn(body_task, c"std-app", 2);
    vTaskStartScheduler();
}

fn item_in(value: &u32) -> *const c_void {
    (value as *const u32).cast()
}

fn item_out(value: &mut u32) -> *mut c_void {
    (value as *mut u32).cast()
}

static SHARED_QUEUE: AtomicUsize = AtomicUsize::new(0);

fn share_queue(queue: QueueHandle_t) {
    SHARED_QUEUE.store(queue as usize, Ordering::SeqCst);
}

fn shared_queue() -> QueueHandle_t {
    SHARED_QUEUE.load(Ordering::SeqCst) as QueueHandle_t
}

const fn blank_queue() -> StaticQueue_t {
    StaticQueue_t { bytes: [0; 768] }
}

/// STD-QUEUE-001: Queue creation
/// @relation(SRS-QUEUE-001)
#[test]
fn std_queue_001_queue_creation() {
    let _guard = test_lock();
    let mut object = blank_queue();
    let mut storage = [0u8; 4 * 4];

    // Step 1: static creation with a fixed length and item size, using caller storage.
    let fixed: QueueHandle_t = xQueueCreateStatic(4, 4, storage.as_mut_ptr(), &mut object);
    assert!(!fixed.is_null());

    // Abnormal inputs: creation fails, so the handle is null.
    let mut other = blank_queue();
    assert!(xQueueCreateStatic(0, 4, storage.as_mut_ptr(), &mut other).is_null());
    assert!(xQueueCreateStatic(4, 4, core::ptr::null_mut(), &mut other).is_null());
    assert!(xQueueCreateStatic(4, 0, storage.as_mut_ptr(), &mut other).is_null());
    assert!(xQueueCreateStatic(4, 4, storage.as_mut_ptr(), core::ptr::null_mut()).is_null());
    assert!(xQueueCreate(0, 4).is_null());

    // Step 2: dynamic creation while the heap can hold the queue.
    let dynamic = xQueueCreate(4, 4);
    assert!(!dynamic.is_null());

    // Step 2: dynamic creation with the heap exhausted.
    let mut size = 4096usize;
    while size >= 16 {
        let block: *mut c_void = pvPortMalloc(size);
        if block.is_null() {
            size /= 2;
        }
    }
    assert!(xQueueCreate(4, 4).is_null());
}

fn copy_by_value_app() {
    // Step 1: send 42.
    let queue = xQueueCreate(1, core::mem::size_of::<u32>() as u32);
    let mut caller = 42u32;
    record(xQueueSend(queue, item_in(&caller), 0) as u32);
    // Step 2: change the caller variable to 0.
    caller = 0;
    record(caller);
    // Step 3: receive into a new variable.
    let mut fresh = 7u32;
    record(xQueueReceive(queue, item_out(&mut fresh), 0) as u32);
    record(fresh);

    // The item size given at creation is the number of bytes copied.
    let small = xQueueCreate(1, 3);
    let mut bytes = [0x11u8, 0x22, 0x33, 0x44];
    record(xQueueSend(small, bytes.as_ptr().cast(), 0) as u32);
    bytes = [0; 4];
    let mut out = [0xEEu8; 4];
    record(xQueueReceive(small, out.as_mut_ptr().cast(), 0) as u32);
    record(u32::from_le_bytes(out).wrapping_add(u32::from(bytes[0])));

    // Interrupt context: the FromISR forms store and return the item by copy as well.
    let mut woken = 0;
    caller = 42;
    vPortSimulateInterruptEnter();
    record(xQueueGenericSendFromISR(queue, item_in(&caller), &mut woken, queueSEND_TO_BACK) as u32);
    caller = 0;
    record(caller);
    fresh = 7;
    record(xQueueReceiveFromISR(queue, item_out(&mut fresh), &mut woken) as u32);
    vPortSimulateInterruptExit();
    record(fresh);
}

/// STD-QUEUE-002: Copy by value
/// @relation(SRS-QUEUE-002)
#[test]
fn std_queue_002_copy_by_value() {
    let _guard = test_lock();
    run_in_task(copy_by_value_app);
    let pass = pdPASS as u32;
    assert_eq!(
        recorded(),
        [pass, 0, pass, 42, pass, pass, 0xEE33_2211, pass, 0, pass, 42]
    );
}

const ITEM_A: u32 = 0xA;
const ITEM_B: u32 = 0xB;
const ITEM_C: u32 = 0xC;
const ITEM_D: u32 = 0xD;

fn receive_now(queue: QueueHandle_t) -> u32 {
    let mut out = 0u32;
    if xQueueReceive(queue, item_out(&mut out), 0) == pdPASS {
        out
    } else {
        u32::MAX
    }
}

fn send_to_back_app() {
    // Inputs: an empty queue.
    let queue = xQueueCreate(3, 4);
    // Step 1: item A by xQueueSend, item B by xQueueSendToBack.
    record(xQueueSend(queue, item_in(&ITEM_A), 0) as u32);
    record(xQueueSendToBack(queue, item_in(&ITEM_B), 0) as u32);
    // Step 2: receive twice.
    record(receive_now(queue));
    record(receive_now(queue));

    // Boundary: the same order holds when the storage wraps and when the queue fills.
    let _ = xQueueSendToBack(queue, item_in(&ITEM_C), 0);
    let _ = xQueueSend(queue, item_in(&ITEM_D), 0);
    let _ = xQueueSendToBack(queue, item_in(&ITEM_A), 0);
    record(receive_now(queue));
    record(receive_now(queue));
    record(receive_now(queue));
}

/// STD-QUEUE-003-01: Send to back
/// @relation(LLR-QUEUE-003-01)
#[test]
fn std_queue_003_01_send_to_back() {
    let _guard = test_lock();
    run_in_task(send_to_back_app);
    let pass = pdPASS as u32;
    assert_eq!(recorded(), [pass, pass, ITEM_A, ITEM_B, ITEM_C, ITEM_D, ITEM_A]);
}

fn send_to_front_app() {
    // Inputs: an empty queue.
    let queue = xQueueCreate(3, 4);
    // Step 1: item A by xQueueSendToBack, then item B by xQueueSendToFront.
    record(xQueueSendToBack(queue, item_in(&ITEM_A), 0) as u32);
    record(xQueueSendToFront(queue, item_in(&ITEM_B), 0) as u32);
    // Step 2: receive once.
    record(receive_now(queue));
    record(receive_now(queue));

    // Boundary: a front send into an empty queue, and front sends that fill the queue.
    let _ = xQueueSendToFront(queue, item_in(&ITEM_C), 0);
    record(receive_now(queue));
    let _ = xQueueSendToBack(queue, item_in(&ITEM_A), 0);
    let _ = xQueueSendToFront(queue, item_in(&ITEM_B), 0);
    let _ = xQueueSendToFront(queue, item_in(&ITEM_D), 0);
    record(receive_now(queue));
    record(receive_now(queue));
    record(receive_now(queue));
}

/// STD-QUEUE-003-02: Send to front
/// @relation(LLR-QUEUE-003-02)
#[test]
fn std_queue_003_02_send_to_front() {
    let _guard = test_lock();
    run_in_task(send_to_front_app);
    let pass = pdPASS as u32;
    assert_eq!(recorded(), [pass, pass, ITEM_B, ITEM_A, ITEM_C, ITEM_D, ITEM_B, ITEM_A]);
}

fn overwrite_app() {
    // Step 1: prime the length-one queue with 1.
    let queue = xQueueCreate(1, 4);
    record(xQueueSend(queue, item_in(&1), 0) as u32);
    // Step 2: overwrite with 2 and receive. The tick count shows the call did not wait.
    let before = xTaskGetTickCount();
    record(xQueueOverwrite(queue, item_in(&2)) as u32);
    record(xTaskGetTickCount().wrapping_sub(before));
    record(uxQueueMessagesWaiting(queue));
    record(receive_now(queue));

    // Boundary: overwrite of an empty length-one queue stores the item.
    record(xQueueOverwrite(queue, item_in(&3)) as u32);
    record(receive_now(queue));

    // A member of a queue set that already holds an item is replaced, not reported a second time.
    let set = xQueueCreateSet(2);
    let member = xQueueCreate(1, 4);
    record(xQueueAddToSet(member, set) as u32);
    let _ = xQueueSend(member, item_in(&1), 0);
    let _ = xQueueOverwrite(member, item_in(&2));
    record(uxQueueMessagesWaiting(set));
    record(receive_now(member));

    // Abnormal: a queue longer than one item. The constraint is reported through the assert hook.
    let longer = xQueueCreate(2, 4);
    let _ = xQueueSend(longer, item_in(&1), 0);
    let hits = ASSERT_HITS.load(Ordering::SeqCst);
    let code = xQueueOverwrite(longer, item_in(&2));
    record(u32::from(code == errQUEUE_FULL));
    record(ASSERT_HITS.load(Ordering::SeqCst).wrapping_sub(hits));
    record(receive_now(longer));
}

/// STD-QUEUE-004: Overwrite a length-one queue
/// @relation(SRS-QUEUE-004)
#[test]
fn std_queue_004_overwrite_a_length_one_queue() {
    let _guard = test_lock();
    run_in_task(overwrite_app);
    let pass = pdPASS as u32;
    assert_eq!(recorded(), [pass, pass, 0, 1, 2, pass, 3, pass, 1, 2, 1, 1, 1]);
}

extern "C" fn late_sender(_arg: *mut c_void) {
    let _ = xQueueSend(shared_queue(), item_in(&ITEM_C), 0);
    let _ = xQueueSend(shared_queue(), item_in(&ITEM_D), 0);
    loop {
        vTaskDelay(portMAX_DELAY);
    }
}

fn receive_app() {
    // Inputs: a queue holding A then B.
    let queue = xQueueCreate(2, 4);
    let _ = xQueueSend(queue, item_in(&ITEM_A), 0);
    let _ = xQueueSend(queue, item_in(&ITEM_B), 0);
    record(uxQueueMessagesWaiting(queue));
    // Step 1: receive once. Step 2: record the item and the waiting count.
    let mut out = 0u32;
    record(xQueueReceive(queue, item_out(&mut out), 0) as u32);
    record(out);
    record(uxQueueMessagesWaiting(queue));
    // The next receive takes the item that is now the oldest.
    record(receive_now(queue));
    record(uxQueueMessagesWaiting(queue));

    // A receive that waits on the empty queue gets the oldest item once one is sent.
    share_queue(queue);
    spawn(late_sender, c"std-send", 1);
    out = 0;
    record(xQueueReceive(queue, item_out(&mut out), portMAX_DELAY) as u32);
    record(out);
}

/// STD-QUEUE-005-01: Receive removes the oldest item
/// @relation(LLR-QUEUE-005-01)
#[test]
fn std_queue_005_01_receive_removes_the_oldest_item() {
    let _guard = test_lock();
    run_in_task(receive_app);
    let pass = pdPASS as u32;
    assert_eq!(recorded(), [2, pass, ITEM_A, 1, ITEM_B, 0, pass, ITEM_C]);
}

extern "C" fn waiting_peeker(_arg: *mut c_void) {
    let mut out = 0u32;
    if xQueuePeek(shared_queue(), item_out(&mut out), portMAX_DELAY) == pdPASS {
        record(0x100 | out);
    }
    loop {
        vTaskDelay(portMAX_DELAY);
    }
}

extern "C" fn waiting_receiver(_arg: *mut c_void) {
    let mut out = 0u32;
    if xQueueReceive(shared_queue(), item_out(&mut out), portMAX_DELAY) == pdPASS {
        record(0x200 | out);
    }
    loop {
        vTaskDelay(portMAX_DELAY);
    }
}

fn peek_app() {
    // Inputs: a queue holding A then B.
    let queue = xQueueCreate(2, 4);
    let _ = xQueueSend(queue, item_in(&ITEM_A), 0);
    let _ = xQueueSend(queue, item_in(&ITEM_B), 0);
    record(uxQueueMessagesWaiting(queue));
    // Step 1: peek twice. Step 2: record both items and both counts.
    for _ in 0..2 {
        let mut out = 0u32;
        record(xQueuePeek(queue, item_out(&mut out), 0) as u32);
        record(out);
        record(uxQueueMessagesWaiting(queue));
    }
    // The order is unchanged: the receives still return A then B.
    record(receive_now(queue));
    record(receive_now(queue));

    // A peek that waited leaves the item in the queue, so a waiting receive also gets it.
    share_queue(queue);
    spawn(waiting_peeker, c"std-peek", 4);
    spawn(waiting_receiver, c"std-recv", 3);
    let _ = xQueueSend(queue, item_in(&ITEM_C), 0);
    record(uxQueueMessagesWaiting(queue));
}

/// STD-QUEUE-005-02: Peek leaves the oldest item
/// @relation(LLR-QUEUE-005-02)
#[test]
fn std_queue_005_02_peek_leaves_the_oldest_item() {
    let _guard = test_lock();
    run_in_task(peek_app);
    let pass = pdPASS as u32;
    assert_eq!(
        recorded(),
        [
            2,
            pass,
            ITEM_A,
            2,
            pass,
            ITEM_A,
            2,
            ITEM_A,
            ITEM_B,
            0x100 | ITEM_C,
            0x200 | ITEM_C,
            0
        ]
    );
}

/// Ticks that pass while `call` runs, and the value it returns.
fn timed(call: impl FnOnce() -> i32) -> (u32, i32) {
    let start = xTaskGetTickCount();
    let code = call();
    (xTaskGetTickCount().wrapping_sub(start), code)
}

fn record_timed(expected: i32, call: impl FnOnce() -> i32) {
    let (ticks, code) = timed(call);
    record(u32::from(code == expected));
    record(ticks);
}

extern "C" fn slot_thief(_arg: *mut c_void) {
    // Two ticks into the sender's wait: free the slot, then fill it again before the sender runs.
    vTaskDelay(2);
    let _ = receive_now(shared_queue());
    let _ = xQueueSend(shared_queue(), item_in(&ITEM_D), 0);
    loop {
        vTaskDelay(portMAX_DELAY);
    }
}

fn timeout_app() {
    // Inputs: a full queue and an empty queue. Timeout of 3 ticks.
    let full = xQueueCreate(1, 4);
    let empty = xQueueCreate(1, 4);
    let _ = xQueueSend(full, item_in(&ITEM_A), 0);
    // Start on a tick edge so that whole ticks are counted.
    vTaskDelay(1);
    let mut out = 0u32;
    let out_ptr = item_out(&mut out);

    // Step 1: send to the full queue with a timeout of 3. The tick count stands in for the sender pin.
    record_timed(errQUEUE_FULL, || xQueueSend(full, item_in(&ITEM_B), 3));
    // Step 2: receive and peek on the empty queue with a timeout of 3.
    record_timed(errQUEUE_EMPTY, || xQueueReceive(empty, out_ptr, 3));
    record_timed(errQUEUE_EMPTY, || xQueuePeek(empty, out_ptr, 3));
    // Step 3: send to a queue with space.
    record_timed(pdPASS, || xQueueSend(empty, item_in(&ITEM_C), 3));

    // Boundary: a timeout of 0 returns the same results without waiting.
    let _ = receive_now(empty);
    record_timed(errQUEUE_FULL, || xQueueSend(full, item_in(&ITEM_B), 0));
    record_timed(errQUEUE_FULL, || xQueueSendToFront(full, item_in(&ITEM_B), 0));
    record_timed(errQUEUE_EMPTY, || xQueueReceive(empty, out_ptr, 0));
    record_timed(errQUEUE_EMPTY, || xQueuePeek(empty, out_ptr, 0));
    // The failed calls changed neither queue.
    record(uxQueueMessagesWaiting(full));
    record(uxQueueMessagesWaiting(empty));

    // A sender that is woken but finds the queue full again still times out 3 ticks after its call.
    share_queue(full);
    spawn(slot_thief, c"std-thief", 3);
    record_timed(errQUEUE_FULL, || xQueueSend(full, item_in(&ITEM_B), 3));
    record(receive_now(full));
}

/// STD-QUEUE-006: Queue timeout results
/// @relation(SRS-QUEUE-006)
#[test]
fn std_queue_006_queue_timeout_results() {
    let _guard = test_lock();
    run_in_task(timeout_app);
    assert_eq!(
        recorded(),
        [1, 3, 1, 3, 1, 3, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 3, ITEM_D]
    );
}

fn messages_waiting_app() {
    // Inputs: a queue of length 4.
    let queue = xQueueCreate(4, 4);
    record(uxQueueMessagesWaiting(queue));
    // Step 1: send twice. Step 2: record the count.
    record(xQueueSend(queue, item_in(&ITEM_A), 0) as u32);
    record(xQueueSend(queue, item_in(&ITEM_B), 0) as u32);
    record(uxQueueMessagesWaiting(queue));

    // Boundary: the count follows the queue up to full and back down to empty.
    let _ = xQueueSend(queue, item_in(&ITEM_C), 0);
    let _ = xQueueSend(queue, item_in(&ITEM_D), 0);
    record(uxQueueMessagesWaiting(queue));
    let _ = xQueueSend(queue, item_in(&ITEM_A), 0);
    record(uxQueueMessagesWaiting(queue));
    for _ in 0..4 {
        let _ = receive_now(queue);
        record(uxQueueMessagesWaiting(queue));
    }
}

/// STD-QUEUE-007-01: Messages waiting
/// @relation(LLR-QUEUE-007-01)
#[test]
fn std_queue_007_01_messages_waiting() {
    let _guard = test_lock();
    run_in_task(messages_waiting_app);
    let pass = pdPASS as u32;
    assert_eq!(recorded(), [0, pass, pass, 2, 4, 4, 3, 2, 1, 0]);
}

fn spaces_available_app() {
    // Inputs: a queue of length 4.
    let queue = xQueueCreate(4, 4);
    record(uxQueueSpacesAvailable(queue));
    // Step 1: send twice. Step 2: record the count.
    record(xQueueSend(queue, item_in(&ITEM_A), 0) as u32);
    record(xQueueSend(queue, item_in(&ITEM_B), 0) as u32);
    record(uxQueueSpacesAvailable(queue));

    // Boundary: the count follows the queue down to full and back up to empty.
    let _ = xQueueSend(queue, item_in(&ITEM_C), 0);
    let _ = xQueueSend(queue, item_in(&ITEM_D), 0);
    record(uxQueueSpacesAvailable(queue));
    let _ = xQueueSend(queue, item_in(&ITEM_A), 0);
    record(uxQueueSpacesAvailable(queue));
    for _ in 0..4 {
        let _ = receive_now(queue);
        record(uxQueueSpacesAvailable(queue));
    }
}

/// STD-QUEUE-007-02: Spaces available
/// @relation(LLR-QUEUE-007-02)
#[test]
fn std_queue_007_02_spaces_available() {
    let _guard = test_lock();
    run_in_task(spaces_available_app);
    let pass = pdPASS as u32;
    assert_eq!(recorded(), [4, pass, pass, 2, 0, 0, 1, 2, 3, 4]);
}

extern "C" fn waiting_sender(arg: *mut c_void) {
    let item = arg as usize as u32;
    if xQueueSend(shared_queue(), item_in(&item), portMAX_DELAY) == pdPASS {
        record(0x300 | item);
    }
    loop {
        vTaskDelay(portMAX_DELAY);
    }
}

fn spawn_sender(label: &core::ffi::CStr, priority: u32, item: u32) {
    let code = xTaskCreate(
        Some(waiting_sender),
        label.as_ptr(),
        2048,
        item as usize as *mut c_void,
        priority,
        core::ptr::null_mut(),
    );
    record(u32::from(code == pdPASS));
}

fn reset_app() {
    // Inputs: a queue that holds two items.
    let queue = xQueueCreate(2, 4);
    let _ = xQueueSend(queue, item_in(&ITEM_A), 0);
    let _ = xQueueSend(queue, item_in(&ITEM_B), 0);
    record(uxQueueMessagesWaiting(queue));
    // Step 1: reset the queue. Step 2: record the count and the later send.
    record(xQueueReset(queue) as u32);
    record(uxQueueMessagesWaiting(queue));
    record(uxQueueSpacesAvailable(queue));
    record(xQueueSend(queue, item_in(&ITEM_C), 0) as u32);
    // The items held before the reset are gone: the next receive is the later item.
    record(receive_now(queue));
    record(receive_now(queue));

    // Boundary: reset of an empty queue.
    record(xQueueReset(queue) as u32);
    record(uxQueueMessagesWaiting(queue));
    // Abnormal: no queue.
    record(u32::from(xQueueReset(core::ptr::null_mut()) == pdFAIL));

    // Tasks wait to send to a full queue. After the reset there is room, and one of them sends.
    let full = xQueueCreate(1, 4);
    let _ = xQueueSend(full, item_in(&ITEM_A), 0);
    share_queue(full);
    spawn_sender(c"std-send-hi", 4, ITEM_C);
    spawn_sender(c"std-send-lo", 3, ITEM_D);
    record(xQueueReset(full) as u32);
    record(uxQueueMessagesWaiting(full));
    record(receive_now(full));
}

/// STD-QUEUE-008-01: Queue reset
/// @relation(LLR-QUEUE-008-01)
#[test]
fn std_queue_008_01_queue_reset() {
    let _guard = test_lock();
    run_in_task(reset_app);
    let pass = pdPASS as u32;
    assert_eq!(
        recorded(),
        [
            2,
            pass,
            0,
            2,
            pass,
            ITEM_C,
            u32::MAX,
            pass,
            0,
            1,
            1,
            1,
            0x300 | ITEM_C,
            pass,
            1,
            0x300 | ITEM_D,
            ITEM_C
        ]
    );
}

extern "C" fn blocked_receiver(_arg: *mut c_void) {
    let mut out = 0u32;
    let _ = xQueueReceive(shared_queue(), item_out(&mut out), portMAX_DELAY);
    // The stand-in for the blocked task pin: this line runs only after the task leaves the receive.
    record(0x400);
    loop {
        vTaskDelay(portMAX_DELAY);
    }
}

fn delete_app() {
    // Step 1: block a task on the empty queue.
    let mut object = blank_queue();
    let mut storage = [0u8; 4];
    let queue = xQueueCreateStatic(1, 4, storage.as_mut_ptr(), &mut object);
    share_queue(queue);
    let waiter = spawn(blocked_receiver, c"std-block", 3);
    record(u32::from(eTaskGetState(waiter) == eTaskState::eBlocked));
    // Step 2: delete the queue. The handle is not used after this call.
    vQueueDelete(queue);
    share_queue(core::ptr::null_mut());
    record(0x401);

    // A queue from the heap gives its memory back when it is deleted.
    let before = xPortGetFreeHeapSize();
    let dynamic = xQueueCreate(4, 4);
    record(u32::from(!dynamic.is_null() && xPortGetFreeHeapSize() < before));
    vQueueDelete(dynamic);
    record(u32::from(xPortGetFreeHeapSize() == before));
}

/// STD-QUEUE-008-02: Queue delete
/// @relation(LLR-QUEUE-008-02)
#[test]
fn std_queue_008_02_queue_delete() {
    let _guard = test_lock();
    run_in_task(delete_app);
    assert_eq!(recorded(), [1, 0x400, 0x401, 1, 1]);
}

fn same(found: QueueHandle_t, expected: QueueHandle_t) -> u32 {
    u32::from(!found.is_null() && found == expected)
}

extern "C" fn waiting_selector(_arg: *mut c_void) {
    let found = xQueueSelectFromSet(shared_queue(), portMAX_DELAY);
    record(0x500 | receive_now(found));
    loop {
        vTaskDelay(portMAX_DELAY);
    }
}

fn queue_set_app() {
    // Inputs: a queue set that contains one member queue, and a separate queue that is not a set.
    let set = xQueueCreateSet(3);
    let member = xQueueCreate(2, 4);
    let plain = xQueueCreate(1, 4);
    // Step 1: add the member. Nothing is readable before the send.
    record(xQueueAddToSet(member, set) as u32);
    record(u32::from(xQueueSelectFromSet(set, 0).is_null()));
    record(xQueueSend(member, item_in(&ITEM_A), 0) as u32);
    // Step 2: select from the set and record the handle.
    record(same(xQueueSelectFromSet(set, 0), member));
    record(receive_now(member));
    record(u32::from(xQueueSelectFromSet(set, 0).is_null()));

    // Step 3: the queue that is not a set, holding data, is not reported as a selected member.
    let _ = xQueueSend(plain, item_in(&ITEM_B), 0);
    record(u32::from(xQueueSelectFromSet(plain, 0).is_null()));
    let handle_sized = xQueueCreate(1, core::mem::size_of::<QueueHandle_t>() as u32);
    let stored: QueueHandle_t = member;
    let _ = xQueueSend(handle_sized, (&stored as *const QueueHandle_t).cast(), 0);
    record(u32::from(xQueueSelectFromSet(handle_sized, 0).is_null()));
    record(uxQueueMessagesWaiting(plain) + uxQueueMessagesWaiting(handle_sized));

    // The set stays readable while the member contains data: two items, two selections.
    let _ = xQueueSend(member, item_in(&ITEM_C), 0);
    let _ = xQueueSend(member, item_in(&ITEM_D), 0);
    record(same(xQueueSelectFromSet(set, 0), member));
    record(receive_now(member));
    record(same(xQueueSelectFromSet(set, 0), member));
    record(receive_now(member));
    record(u32::from(xQueueSelectFromSet(set, 0).is_null()));

    // A semaphore member with data makes the set readable as well.
    let sem = xSemaphoreCreateBinary();
    record(xQueueAddToSet(sem, set) as u32);
    record(xSemaphoreGive(sem) as u32);
    record(same(xQueueSelectFromSet(set, 0), sem));
    record(xSemaphoreTake(sem, 0) as u32);

    // An empty set: the wait ends after the tick count given, with no member.
    vTaskDelay(1);
    let start = xTaskGetTickCount();
    record(u32::from(xQueueSelectFromSet(set, 2).is_null()));
    record(xTaskGetTickCount().wrapping_sub(start));

    // Abnormal: a member that holds data, or that is already in a set, is not added.
    record(u32::from(xQueueAddToSet(plain, set) == pdFAIL));
    record(u32::from(xQueueAddToSet(member, set) == pdFAIL));

    // A task that waits on the set is woken by a send to the member.
    share_queue(set);
    spawn(waiting_selector, c"std-select", 3);
    record(xQueueSend(member, item_in(&ITEM_B), 0) as u32);

    // A queue removed from the set no longer makes the set readable.
    record(xQueueRemoveFromSet(member, set) as u32);
    let _ = xQueueSend(member, item_in(&ITEM_A), 0);
    record(u32::from(xQueueSelectFromSet(set, 0).is_null()));
}

/// STD-QUEUE-009: Queue set
/// @relation(SRS-QUEUE-009)
#[test]
fn std_queue_009_queue_set() {
    let _guard = test_lock();
    run_in_task(queue_set_app);
    let pass = pdPASS as u32;
    assert_eq!(
        recorded(),
        [
            pass,
            1,
            pass,
            1,
            ITEM_A,
            1,
            1,
            1,
            2,
            1,
            ITEM_C,
            1,
            ITEM_D,
            1,
            pass,
            pass,
            1,
            pass,
            1,
            2,
            1,
            1,
            0x500 | ITEM_B,
            pass,
            pass,
            1
        ]
    );
}
