# Same-tick wake order: first blocked, first ready

## Problem

When several tasks' delays expire on the same tick, OxideRTOS readies them last-blocked first:
`Trie::insert` (src/kernel/mod.rs) pushes each wake link at the front of its tick's leaf list and
`advance_one_tick` walks that list from the head. The FreeRTOS Kernel V11.3.3 reference keeps the
delayed list sorted by wake time and inserts an equal wake time after the existing ones
(`vListInsert`), so same-tick waiters become ready first-blocked first.

Seen in the vendor examples: Heartbeat and Heartbeats-cursor send 0x104 and 0x105 (two priority 2
tasks waking at 2000 ms) in the opposite order to their C originals.

## Design

- New requirement SRS-TIME-011 in reqs/srs/cap_timing.sdoc: tasks whose delay expires on the same
  tick are made ready in the order they entered the Blocked state, as the reference does. Committed
  before the code.
- `TrieNode` gains `tail`; `insert` appends at the tail, `remove` keeps `tail` right, `take` clears it.
  Constant time, so SRS-TIME-006/007 bounds are unchanged (no walk of the leaf list).
- Timers share the trie; their same-tick expiry order becomes first-armed first, as the reference's
  timer list is.

## Questions (defaults taken)

1. New requirement or edit SRS-TIME-007? New SRS-TIME-011 (one behaviour per requirement).
2. Parent? SSS-BEH-001 (behaviour of the reference).
3. Walk to the end instead of a tail pointer? No: that grows with tasks per tick (SRS-TIME-006).
4. Also order timers FIFO? Yes, same structure and same reference behaviour.
5. Equal-tick wakes from queue timeouts? Same trie, same order.
6. Different priorities waking together? Priority still decides; order only matters within a priority.
7. STD test case? A host test in the kernel test suite names SRS-TIME-011; an sdoc test case is left
   to the requirements owners.
8. Re-run all vendor comparisons? Only Heartbeat and Heartbeats-cursor depend on it; the other ports
   have no same-tick, same-priority wakes in their windows. Their records stay.
9. Tick wrap? Unaffected; the trie keys are full ticks.
10. Delete a waiting task? `remove` unlinks it and keeps head/tail consistent.

## TODOs

- [x] Save this plan
- [ ] Add SRS-TIME-011
- [ ] FIFO leaf lists with a host test
- [ ] Re-run the Heartbeat and Heartbeats-cursor comparisons and pages
