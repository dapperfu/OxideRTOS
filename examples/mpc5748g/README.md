# DEVKIT-MPC5748G bring-up examples

@relation(LLR-PORT-002-01)
@relation(LLR-PORT-002-02)
@relation(LLR-PORT-002-03)
@relation(SRS-PORT-002)

Startup stubs for three independently linked images:

| File | Core | ISA class | Role |
| --- | --- | --- | --- |
| `z4a_boot.s` | z4a | e200z4 | BAM boot stub |
| `z4b_startup.s` | z4b | e200z4 | Secondary z4 park stub |
| `z2_startup.s` | z2 | e200z2 | AMP park stub |

Build with `make devkit-mpc5748g-z4a`, `make devkit-mpc5748g-z4b`,
`make devkit-mpc5748g-z2`, or `make devkit-mpc5748g`.

Configuration notes: `targets/mpc5748g-configs.md`.
Assumption gaps / BLOCKED manuals: `targets/mpc5748g-assumptions.md`.
Shared memory / ICC: `targets/mpc5748g-shared-memory-icc.md`.
