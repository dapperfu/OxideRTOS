# sil_compare against the committed C build

## Problem

`vendor_examples/tools/sil_compare.py` runs the C image found in the NXP examples working tree. `Buttons_Pot_CAN_MPC5744P.elf` there was rebuilt on 2026-12-23 at 04:46, is not committed, and faults in IVOR6 under SIL. The gold standard is the committed C build.

## Design

- By default, read the C ELF from the NXP repository's `HEAD` with `git show` into a temporary file and run that.
- `--c-elf PATH` runs a given C ELF instead (for example the working-tree build).
- Print which C image ran and, for the committed one, its commit.
- Fail (exit 2) when the ELF is not committed, rather than silently falling back to the working tree.

## Questions (answered with defaults)

1. Committed at `HEAD` or at a fixed commit? `HEAD`; `--c-elf` covers anything else.
2. Fall back to the working tree when the ELF is not committed? No, exit 2.
3. Warn when the working-tree ELF differs from the committed one? Yes, one line.
4. Keep the extracted ELF? No, it lives in the run's temporary directory.
5. Does `qemu_test.py` still come from the working tree? Yes, only the ELF changes.
6. Change the NXP repository? No.
7. Re-run LED_Blink_XCP too? No, its C ELF matches `HEAD`; checked by the warning.
8. Record the Buttons result in the README? Yes, replace the 04:46 note.
9. Symbols for `nm`: from the extracted ELF itself? Yes, same file.
10. Option name: `--c-elf`.

## TODOs

- [x] Save this plan to `plans/`
- [x] sil_compare.py uses the committed C ELF by default, `--c-elf` overrides
- [ ] Buttons_Pot_CAN comparison re-run against the committed build
- [ ] README status updated
