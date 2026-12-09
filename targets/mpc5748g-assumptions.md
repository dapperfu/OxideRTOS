# DEVKIT-MPC5748G NXP assumption register

@relation(LLR-PORT-002-03)
@relation(SRS-PORT-002)

This file records provisional bring-up assumptions and named manuals that are
missing. Physical secondary-core release remains **BLOCKED** until those
manuals are available and the sequence is filled in.

## BLOCKED manuals (named)

| Document | Why it is required | Status |
| --- | --- | --- |
| NXP MPC5748G Reference Manual | Exact flash/SRAM map, BAM reset record, MC_ME / MC_RGM secondary-core release, INTC multi-core routing, cache/SMP coherency hooks | **BLOCKED** — not present under `reference/` |
| NXP MPC5748G Data Sheet | Package, clock defaults, voltage domains for HIL | **BLOCKED** |
| NXP e200z420 Core Reference Manual | Confirm z4a/z4b `-mcpu` (desired `e200z4204n3`) and VLE/EFPU features | **BLOCKED** |
| NXP e200z210 Core Reference Manual | Confirm z2 `-mcpu` (desired `e200z210n3`) and soft/hard float | **BLOCKED** |
| NXP DEVKIT-MPC5748G User Guide | OpenSDA / P&E debug path, default clocks, LED/GPIO for HIL | **BLOCKED** |
| `reference/MPC5748G.md` instruction ledger | Custom clang rejects `e200z4204n3` / `e200z210n3` until each opcode is recorded here | **BLOCKED** — file absent |

### Scaffolding `-mcpu` fallback (development only)

Until the ledger and core manuals exist, `Makefile` assembles stubs with:

| Core | Desired (BLOCKED) | Scaffolding fallback |
| --- | --- | --- |
| z4a / z4b | `e200z4204n3` | `e200z4251n3` (multilib present) |
| z2 | `e200z210n3` | `e200z1` + `-msoft-float` (multilib present) |

These fallbacks are not claims of silicon identity.

## Provisional memory map (software scaffolding only)

These addresses are **assumptions** for independent image layout. They are not
qualified measurements.

| Region | Origin | Length | Owner |
| --- | --- | --- | --- |
| z4a flash (boot) | `0x01000000` | 1 MiB | Boot / SMP domain image |
| z4b flash | `0x01100000` | 1 MiB | Secondary z4 image |
| z2 flash | `0x01200000` | 1 MiB | AMP image |
| z4a private SRAM | `0x40000000` | 192 KiB | z4a stacks / BSS |
| z4b private SRAM | `0x40030000` | 192 KiB | z4b stacks / BSS |
| z2 private SRAM | `0x40060000` | 192 KiB | z2 stacks / BSS |
| Shared + ICC SRAM | `0x40090000` | 192 KiB | See `mpc5748g-shared-memory-icc.md` |

## Secondary-core release sequence

**Status: BLOCKED** (missing NXP MPC5748G Reference Manual).

When manuals arrive, this section shall name, in order:

1. Boot core (z4a) BAM entry and early MC_ME / clock enable steps.
2. Programming of each secondary core start address (expected MC_ME CADDR-class register).
3. Mode transition that releases z4b and z2 without illegal ISA migration.
4. Handshake symbols in shared SRAM that prove the secondary image reached `_oxide_boot_z4b` / `_oxide_boot_z2`.

Until then, startup stubs park after private stack setup and do **not** claim a
verified release path. Owner flash/HIL must record BLOCKED for secondary start.
