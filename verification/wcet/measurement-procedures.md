# WCET measurement procedures (DEVKIT)

## Requirement

`SRS-VER-004`.

## Scope

Procedures for DEVKIT-MPC5744P and DEVKIT-MPC5748G. Measurements complement analysis and are **not** absolute WCET proof.

## Common setup

1. Build the development image (`make devkit` or MPC5748G image targets).
2. Flash with OpenSDA or the owner debugger (development path only; excluded from `make qualified`).
3. Use a GPIO or analyzer channel, or a cycle counter if available on the core.
4. Disable or bound application hooks during measurement windows.
5. Record ambient temperature, clock configuration, and software revision.

## Operations to measure

- Context switch (yield to equal-priority peer)
- Ready selection under stated ready-list population
- Tick handler with 0 and N delayed wakes
- Mutex inherit / disinherit path
- Multicore IPI round-trip (MPC5748G only)

## Import

Place owner CSV/logs under `verification/owner/wcet/` using the naming in `verification/owner/README.md`. Compare each measured sample to the analytical bound in `analytical-bounds.md` without treating the sample as proof.

## Status

Physical measurement: **BLOCKED** until owner imports results.
