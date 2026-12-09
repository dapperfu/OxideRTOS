# Owner flash procedure — DEVKIT-MPC5748G

@relation(LLR-PORT-002-05)
@relation(SRS-PORT-002)

## Preconditions

- Built images from `make devkit-mpc5748g` (or per-core targets).
- NXP/OpenSDA or P&E programmer attached to DEVKIT-MPC5748G.
- Manuals listed in `targets/mpc5748g-assumptions.md` consulted for erase
  granularity and BAM location (otherwise record ASSUMPTION risk).

## Steps

1. Confirm ELF/HEX exist:
   - `target/powerpc-mpc5748g-z4a-none-eabi/release/devkit-mpc5748g/z4a.elf` (+ `.hex`)
   - `.../z4b.elf` (+ `.hex`)
   - `.../z2.elf` (+ `.hex`)
2. Program z4a (boot) first; reset and confirm BAM entry if the tool reports it.
3. Program z4b and z2 into their assumed flash windows (`0x01100000`,
   `0x01200000`) only after confirming the map against the reference manual.
4. Store programmer logs under `results/flash-<date>.log`.
5. If the board or programmer is absent, write `results/flash-BLOCKED.txt`
   with the reason and stop. Do not claim success.

## Current physical status

**BLOCKED** — no physical flash performed in this repository state.
