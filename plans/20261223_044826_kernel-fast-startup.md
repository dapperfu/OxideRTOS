# Fast kernel start-up

## Problem

Under SIL, OxideRTOS reaches its first task about 18 ms after the LED pins are
set up; FreeRTOS in the NXP C image takes about 0.2 ms. The LED_Blink_XCP
port therefore runs 18 ms late against its C original (`-d exec` profile of
`led_blink_xcp.elf` before `xcp_task`):

- `Kernel::reset` (first `with_kernel`): `*self = Self::empty()` builds the
  110 KB kernel state as a temporary and copies it (7 `memcpy` calls, 183k
  blocks), then both tries are rebuilt node by node (2,058 `memset` calls).
- Boot: the same 110 KB is in `.data` (heap meta 0xFF, config bools), copied
  from flash a word at a time (55k blocks, 2.3 ms).

## Design

1. Kernel: the static's const initial value is already the reset state.
   `Trie::initial()` builds the free list in a `const fn`; `Kernel::initial()`
   is `empty()` with those tries. The first borrow only does the part that is
   not const (the timer queue points into the kernel itself).
   `oxide_test_reset` keeps the full reset. Same state, same behaviour; no
   requirement changes.
2. Boot file: `.bss` zero and `.data` copy move 8 words per step with
   `e_stmw`/`e_lmw`, with a word loop for the tail.

## Questions (answered with defaults, user may override)

1. Change behaviour or API of any kernel call? No; only how the initial state
   is produced.
2. Requirements changes? None: no requirement names start-up time. Commits
   carry `Requirements: N/A`.
3. Move `KERNEL` to `.bss` (all-zero initial state)? Not now: it needs the heap
   meta sentinel, free counts and config bools re-encoded; the faster copy gets
   the boot cost under 0.3 ms without that.
4. Keep `oxide_test_reset` a full reset? Yes; host tests depend on it.
5. Keep the trie free-list layout (child[0] chain 1..N-1)? Yes, identical.
6. Unroll with `e_lmw`/`e_stmw` (r24..r31) or a 4x word loop? lmw/stmw: one
   instruction moves 32 bytes; registers r24..r31 are free in boot code.
7. Section alignment assumptions? Word aligned only; tail loop covers sizes not
   a multiple of 32.
8. Verify how? Host `cargo test` for the kernel, the devkit and vendor images
   build, `sil_compare.py` on LED_Blink_XCP and Buttons_Pot_CAN.
9. Qualified build (`make qualified`) affected? Only kernel source; run it if
   it exists in the Makefile.
10. Other boards' boot files? Only the DEVKIT boot file exists.
11. Measure again with the `-d exec` profile? Yes, blocks before the first task.

## TODOs

- [x] Save this plan in `plans/`.
- [x] Kernel: const initial state, cheap first borrow.
- [x] Boot file: block copy and zero.
- [x] Host tests and qualified build pass (no qualified target in the Makefile; 184 host test groups pass).
- [x] LED_Blink_XCP `sil_compare.py` EQUIVALENT; Buttons_Pot_CAN port unchanged in result (its C image was rebuilt meanwhile and now faults).
