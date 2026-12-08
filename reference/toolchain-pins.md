# Toolchain pins

Recorded 2026-12-08. Development tools only. Not qualified under DO-330 / ISO 26262-8 / IEC 61508-3.

| Tool | Pin |
| --- | --- |
| Host rustc | 1.98.1 (48a229cea 2026-09-01) |
| Nightly rustc (DEVKIT) | 1.102.0-nightly (d25cb0721 2026-12-06) |
| e200 toolchain root | `/opt/e200-toolchain/` |
| powerpc-unknown-eabi-clang | LLVM 24.0.0git (`dapperfu/llvm-project` 1c3a400a9a23bb16d4e13128dedb2b1f565a3b71 observed earlier) |
| Rust → e200 path | nightly + custom JSON target + bitcode/llc/clang link (`make devkit`) |
| OpenSDA | `/opt/e200-toolchain/bin/opensda` (development programmer) |

## Tool qualification gap

All listed compilers, linkers, programmers and QEMU (absent) remain unqualified for certified or safety-related builds. `make qualified` must not silently depend on unqualified flash or QEMU paths.
