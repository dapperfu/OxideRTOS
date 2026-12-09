# MC/DC verification package

## Requirement

`SRS-VER-001`, `SRS-VER-002` (`STD-VER-001`, `STD-VER-002`).

## Tooling

- Nightly rustc with `-C instrument-coverage -Zcoverage-options=condition`
- Matching `llvm-profdata` / `llvm-cov` from `rustup component add llvm-tools-preview --toolchain nightly`
- System LLVM 18 is **not** used for nightly profraw (version mismatch)

Branch coverage alone is **not** claimed as MC/DC.

## Artifacts

| File | Role |
| --- | --- |
| `bool-report.txt` / `bool-show.txt` | Known-boolean condition-coverage reference suite |
| `host-instrumented-test.log` | Host test run under condition instrumentation |
| `host-report.txt` | Merged host condition-coverage report |
| `gaps.md` | Infeasible / not-executed labeling |

## Gaps

See `gaps.md`. Host MC/DC does not cover e200 assembly, target-only ISRs, or unexecuted ports.
