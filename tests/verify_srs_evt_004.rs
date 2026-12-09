//! Host verification of xEventGroupSync, written from the requirement text and STD-EVT-004.
//!
//! @relation(SRS-EVT-004)

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
use oxide_rtos::{
    pdPASS, portMAX_DELAY, test_lock, vTaskDelay, vTaskEndScheduler, vTaskStartScheduler, xEventGroupClearBits,
    xEventGroupCreate, xEventGroupSetBits, xEventGroupSync, xTaskCreate, xTaskGetTickCount, EventGroupHandle_t,
};

static GROUP: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static A_DONE: AtomicBool = AtomicBool::new(false);
static B_CALLED: AtomicBool = AtomicBool::new(false);
static A_DONE_BEFORE_B: AtomicBool = AtomicBool::new(true);
static A_SAW_B: AtomicBool = AtomicBool::new(false);
static R: [AtomicU32; 10] = [const { AtomicU32::new(u32::MAX) }; 10];

fn group() -> EventGroupHandle_t {
    GROUP.load(Ordering::SeqCst) as EventGroupHandle_t
}

extern "C" fn task_a(_arg: *mut c_void) {
    let g = group();
    // First rendezvous: A sets 0x1 and waits for 0x3.
    R[0].store(xEventGroupSync(g, 0x1, 0x3, portMAX_DELAY), Ordering::SeqCst);
    A_SAW_B.store(B_CALLED.load(Ordering::SeqCst), Ordering::SeqCst);
    A_DONE.store(true, Ordering::SeqCst);
    // Let B finish its call.
    vTaskDelay(2);
    R[2].store(xEventGroupClearBits(g, 0), Ordering::SeqCst);
    // Already set: 0x2 is set, the call sets 0x1, and returns without a wait.
    let _ = xEventGroupSetBits(g, 0x2);
    let start = xTaskGetTickCount();
    R[3].store(xEventGroupSync(g, 0x1, 0x3, 5), Ordering::SeqCst);
    R[4].store(xTaskGetTickCount().wrapping_sub(start), Ordering::SeqCst);
    R[5].store(xEventGroupClearBits(g, 0), Ordering::SeqCst);
    // Timeout: the other rendezvous bit is never set.
    let start = xTaskGetTickCount();
    R[6].store(xEventGroupSync(g, 0x1, 0x3, 3), Ordering::SeqCst);
    R[7].store(xTaskGetTickCount().wrapping_sub(start), Ordering::SeqCst);
    R[8].store(xEventGroupClearBits(g, 0), Ordering::SeqCst);
    vTaskEndScheduler();
}

extern "C" fn task_b(_arg: *mut c_void) {
    let g = group();
    A_DONE_BEFORE_B.store(A_DONE.load(Ordering::SeqCst), Ordering::SeqCst);
    B_CALLED.store(true, Ordering::SeqCst);
    R[1].store(xEventGroupSync(g, 0x2, 0x3, portMAX_DELAY), Ordering::SeqCst);
    vTaskDelay(portMAX_DELAY);
}

fn check<T: PartialEq + core::fmt::Debug>(bad: &mut Vec<String>, got: T, want: T, what: &str) {
    if got != want {
        bad.push(format!("{what}: expected {want:?}, got {got:?}"));
    }
}

#[test]
fn sync_waits_for_every_rendezvous_bit() {
    let _guard = test_lock();
    let g = xEventGroupCreate();
    assert!(!g.is_null());
    GROUP.store(g, Ordering::SeqCst);
    let code = xTaskCreate(
        Some(task_a),
        c"a".as_ptr(),
        2048,
        core::ptr::null_mut(),
        2,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    let code = xTaskCreate(
        Some(task_b),
        c"b".as_ptr(),
        2048,
        core::ptr::null_mut(),
        1,
        core::ptr::null_mut(),
    );
    assert_eq!(code, pdPASS);
    vTaskStartScheduler();
    let r: Vec<u32> = R.iter().map(|v| v.load(Ordering::SeqCst)).collect();
    let mut bad = Vec::new();
    check(
        &mut bad,
        A_DONE_BEFORE_B.load(Ordering::SeqCst),
        false,
        "A does not finish before B calls",
    );
    check(
        &mut bad,
        A_SAW_B.load(Ordering::SeqCst),
        true,
        "A finishes after B calls",
    );
    check(&mut bad, r[0] & 0x3, 0x3, "A returns with every rendezvous bit");
    check(&mut bad, r[1] & 0x3, 0x3, "B returns with every rendezvous bit");
    check(
        &mut bad,
        r[2],
        0,
        "the rendezvous bits are cleared after the rendezvous",
    );
    check(
        &mut bad,
        r[3] & 0x3,
        0x3,
        "the already-set call returns every rendezvous bit",
    );
    check(&mut bad, r[4], 0, "the already-set call does not wait");
    check(&mut bad, r[5], 0, "the already-set call clears the rendezvous bits");
    check(&mut bad, r[6], 0x1, "the timeout returns the bits then set");
    check(&mut bad, r[7], 3, "the timeout lasts 3 ticks");
    check(&mut bad, r[8], 0x1, "a timeout does not clear the bits");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
