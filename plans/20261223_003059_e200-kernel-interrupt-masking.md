# e200 kernel interrupt masking

## Problem

Under QEMU (`devkit-mpc5744p`, PLL lock poll skipped by debugger) the STM tick
ISR entered while a task was inside `Trie::insert` from `xTaskDelayUntil`.
`with_kernel` (src/kernel/run.rs) hands out `&mut Kernel` with interrupts on;
`crit` and `irq_masked` are counters only. The ISR mutated the same kernel and
switched tasks, which ended in a jump to `0xA5A5A5A4` (stack paint) or in idle
with MSR[EE]=0. The LEDs light once and never toggle again.

## Design

- Port: `irq_save() -> u32` and `irq_restore(u32)`. On e200 these are
  `mfmsr; wrteei 0` and `wrtee`. On the host they do nothing.
- `with_kernel`: mask around the body, restore the previous state after.
  Nested calls and calls from the ISR (EE already 0) stay correct.
- `reschedule`: hold the mask from `plan()` through `port::switch`. `plan()`
  sets `current` to the new task before the stack changes; a tick in that
  window would save the old stack into the new task's slot. The resumed
  context restores its own saved state after the switch returns.
- Switching from the tick ISR stays as it is: the ISR frame with SRR0/SRR1
  is on the interrupted task's stack, and `rfi` restores EE when that task
  resumes.

## Found during verification

With masking in place QEMU still aborted. A watchpoint on GREEN's saved SP
showed a fresh task starting with r1 exactly at the top of its stack. The
EABI callee stores LR at 4(r1) of its caller's frame, so the first call
wrote into the TCB that sits above the stack. `prepare_stack` must leave
16 bytes (back chain = 0, LR save slot) above the switch frame.

With the stack fix QEMU no longer aborted, but idle ended up running with
MSR[EE]=0 for good. The external ISR in `examples/devkit_mpc5744p_boot.s`
saves SRR0 at 4(r1); `oxide_on_tick` stores its LR in that word, so `rfi`
returned into the ISR epilogue, which then ran again on the frame above and
restored SRR1 = 0.

## Questions (answered with defaults; the user said "Fix masking first")

1. Mask with MSR[EE] or INTC CPR? Default: MSR[EE]; only one interrupt source is used and it is simplest.
2. Should critical sections (`vTaskEnterCritical`) also mask in hardware while held? Default: not in this change; `with_kernel` already protects every kernel access. Follow-up.
3. Should `taskDISABLE_INTERRUPTS` really clear EE? Default: not in this change (same follow-up).
4. Allow nested interrupts above the tick? Default: no; EE stays off in the ISR.
5. Keep the context switch inside the tick ISR or defer it to ISR exit? Default: keep; verified safe above.
6. Mask hooks (tick, overflow) that run inside `reschedule`? Default: yes, they run masked.
7. Change the host build? Default: no; host primitives are no-ops so tests are unchanged.
8. Add an STD/requirement change? Default: no; this implements existing SRS-KRN-002 and SRS-KRN-001 behaviour.
9. Fix the QEMU PLLDIG gap in the QEMU fork now? Default: no; separate repository.
10. Add CAN to an example now? Default: no; after masking is verified.
11. Verify on hardware? Default: QEMU only in this change; hardware is the user's bench.

## TODO

- [x] Save this plan to `plans/`
- [x] Add `irq_save`/`irq_restore` to the e200 and host ports
- [x] Mask interrupts in `with_kernel` and across `reschedule`
- [x] Reserve the EABI back-chain and LR save words above a new task's first frame in `prepare_stack`
- [x] Move SRR0 out of the callee LR save word (offset 4) in the boot file's external ISR frame
- [x] Host tests pass; rgb_blink toggles all three LEDs under QEMU (PLL poll skipped)

## Result

Host tests pass. Under QEMU with `-icount shift=auto` and the PLL lock poll
skipped by debugger, rgb_blink and devkit-mpc5744p blink at their rates for
20 s. In QEMU real-time mode both still freeze after seconds:
`stm::rearm_periodic` writes CMP = now + period once, and host jitter longer
than one tick leaves CMP behind CNT until the counter wraps. Follow-up.
