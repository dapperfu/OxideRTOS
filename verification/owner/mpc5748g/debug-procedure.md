# Owner debug procedure — DEVKIT-MPC5748G

@relation(LLR-PORT-002-05)
@relation(SRS-PORT-002)

## Preconditions

- Images flashed or loaded via the debug probe.
- Probe supporting multi-core e200 attach (OpenSDA / P&E / Lauterbach as owned).

## Steps

1. Attach to z4a; break at `_oxide_boot_z4a`; confirm stack near `__stack_top`.
2. Inspect shared handshake word at assumed `0x40090000` for marker `0x00005A41`.
3. Attempt secondary attach to z4b / z2 only after a documented MC_ME release.
   If release remains BLOCKED (`targets/mpc5748g-assumptions.md`), record
   secondary attach as BLOCKED and do not invent core-run evidence.
4. For ISA checks: confirm z4 images use z4 `-mcpu` objects and z2 uses
   `e200z210n3`; refuse any debug script that copies a z4 TCB onto z2.
5. Save GDB/probe transcripts under `results/debug-<date>/`.

## Current physical status

**BLOCKED** — no probe session imported.
