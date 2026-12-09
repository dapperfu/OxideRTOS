# Host verification results snapshot

| Field | Value |
| --- | --- |
| Date | 2026-12-08 |
| Source revision | 31068e428921af613294a753a3f1fb1839b99132 |
| Compiler | rustc 1.98.1 |
| Environment | Linux host x86_64 |
| Independence | NOT independent (agent-authored) |

| Suite | Result |
| --- | --- |
| cargo test lib unit (heap, multicore) | PASS |
| tests/boot.rs | PASS |
| tests/behavior.rs (14) | PASS |
| tests/objects.rs (8) | PASS |
| tests/buffers.rs (2) | PASS |
| make c-abi-headers | PASS |
| cargo check thumbv7em-none-eabihf qualified | PASS |
| cargo check riscv32imac-unknown-none-elf qualified | PASS |
| make devkit (ELF+HEX) | PASS |
| make flash | BLOCKED (no programmer/serial on agent host) |
| QEMU e200 | BLOCKED |
| Physical HIL | BLOCKED |
