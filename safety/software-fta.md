# Software fault tree analysis (engineering draft)

Top event (software-item scoped): **Ready higher-priority task misses its deadline because of OxideRTOS kernel behavior.**

```text
Top: Higher-priority ready task misses deadline
├─ Scheduler selects wrong task
│  ├─ Ready-list corruption
│  ├─ Priority field incorrect
│  └─ Affinity excludes only available core
├─ Kernel critical section too long
│  ├─ Unbounded search
│  └─ Nested critical-section bug
├─ Priority inversion unbounded
│  ├─ Mutex used without inheritance
│  └─ Inheritance not restored
├─ Interrupt masking too long
│  └─ Port critical section error
└─ Tick / timekeeping error
   ├─ Missed tick ISR
   └─ Tick rollover mishandled
```

Related requirements: SSS-HRT-001, SSS-SAF-001, SRS-PREC-001, SRS-SAF-001, SRS-MC-006.

This tree does not assign ASIL/DAL. Cut-set quantification is deferred until configuration-specific WCET data exist.
