# MC/DC gap labeling

## Requirement

`SRS-VER-002`.

## Labeled gaps

| Path class | Status | Notes |
| --- | --- | --- |
| Host Rust kernel paths exercised by `cargo +nightly test` | Instrumented | Condition coverage via `-Zcoverage-options=condition` |
| Known-boolean reference (`decide`) | Covered in `bool-report.txt` | Demonstrates condition instrumentation |
| PowerPC e200 assembly context switch | Not executed | Target/assembly gap; host report must not claim coverage |
| Target-only ISR entry on DEVKIT | Not executed | Requires owner HIL |
| Cortex-M / RISC-V port asm paths | Not executed on host x86_64 | Separate target evidence required |
| Infeasible affinity masks with `configNUMBER_OF_CORES == 1` | Infeasible on qualified single-core | Exercised under `multicore-host` feature only |

## Over-claim rule

Do not present host condition coverage as MC/DC evidence for assembly or ISR paths that did not execute.
