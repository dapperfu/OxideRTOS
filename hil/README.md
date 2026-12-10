# OxideRTOS HIL (DEVKIT-MPC5744P)

<!-- @relation(SRS-TIME-001) Bench and evidence model for the STD-TIME-001 case. -->

Development hardware-in-the-loop harness for the NXP DEVKIT-MPC5744P.

This tree is **not** a certified build path. The e200 clang toolchain and OpenSDA
programmer need qualification before use on a certification build. `make qualified`
does not invoke these HIL targets.

## Evidence model (STP)

Four GPIO channels to a logic analyzer (Saleae-class, ≥4 channels, tick-resolvable):

| Channel | Role |
|---------|------|
| CH0 | Stimulus |
| CH1 | Low-priority task body |
| CH2 | High-priority task body |
| CH3 | Tick hook |

Pin-to-pad detail: [`devkit_mpc5744p/pinmap.md`](devkit_mpc5744p/pinmap.md).

Arm the analyzer **before** the scheduler runs. v1 scoring is **human**: save the
capture under `results/<TEST_CASE_UID>/` and apply the STD evaluation criteria.
Do not treat a flashed image alone as a pass.

## Build and flash

```text
make hil-build UID=STD-TIME-001
make hil-flash UID=STD-TIME-001
```

Optional: `CONFIG=qualified` (default). Named alternate FreeRTOSConfig overrides
live under `devkit_mpc5744p/config/overrides/` for later cases; the Rust image
path for v1 builds the qualified configuration only.

Missing or unknown `UID` fails the Make target.

## Captures

Store analyzer captures and notes in:

```text
hil/results/<TEST_CASE_UID>/
```

That directory is gitignored except for `.gitignore`. Suggested names:

- `capture.sal` (or vendor export)
- `notes.md` (pass/fail and scoring notes)

## Cases

Case apps live under `devkit_mpc5744p/cases/`. Each image contains **one**
`TEST_CASE_UID`. The test application uses IF-API and GPIO only.
