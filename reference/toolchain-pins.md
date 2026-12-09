# Toolchain pins

Recorded 2026-12-08. Development tools only. Not qualified under DO-330 / ISO 26262-8 / IEC 61508-3.

| Tool | Pin |
| --- | --- |
| Host rustc | 1.98.1 (48a229cea 2026-09-01) |
| Nightly rustc (DEVKIT / MC/DC) | 1.102.0-nightly (d25cb0721 2026-12-06) |
| Host LLVM coverage tools | `/usr/lib/llvm-18/bin/llvm-cov`, `/usr/lib/llvm-18/bin/llvm-profdata` (Ubuntu LLVM 18.1.3) |
| MC/DC instrumentation flag | `-C instrument-coverage -Zcoverage-options=condition` on nightly (legacy `mcdc` token rejected by this nightly) |
| `cargo-llvm-cov` | Install attempted 2026-12-08; see gaps |
| e200 toolchain root | `/opt/e200-toolchain/` |
| powerpc-unknown-eabi-clang | LLVM 24.0.0git (`dapperfu/llvm-project` 1c3a400a9a23bb16d4e13128dedb2b1f565a3b71 observed earlier) |
| Rust → e200 path | nightly + custom JSON target + bitcode/llc/clang link (`make devkit`) |
| OpenSDA | `/opt/e200-toolchain/bin/opensda` (development programmer) |
| QEMU project tree | Absent (`/projects/qemu` missing); see `reference/qemu-inspect.md` |

## MC/DC availability (2026-12-08)

| Check | Result |
| --- | --- |
| Nightly toolchain installed | Yes (`nightly-x86_64-unknown-linux-gnu`) |
| `-Zcoverage-options=condition` accepted | Yes (compile to object succeeded) |
| Legacy `-Zcoverage-options=mcdc` | Rejected; valid values are `block` \| `branch` \| `condition` |
| System `llvm-cov` / `llvm-profdata` | Present (LLVM 18.1.3) |
| `rustup component add llvm-tools-preview` (nightly) | Installed 2026-12-08; use toolchain `llvm-profdata`/`llvm-cov` (not system LLVM 18) for nightly profraw |
| `cargo install cargo-llvm-cov` | Available under `/tmp/cargo-llvm-cov-root/bin` when installed with writable `TMPDIR` |

OxideRTOS MC/DC evidence shall use nightly condition coverage plus system LLVM 18 report tools. Do not equate branch coverage with MC/DC.

## Tool qualification gap

All listed compilers, linkers, programmers and QEMU remain unqualified for certified or safety-related builds. `make qualified` must not silently depend on unqualified flash or QEMU paths.
