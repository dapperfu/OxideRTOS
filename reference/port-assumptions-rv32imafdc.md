# RV32IMAFDC port assumptions

Requirement: SSS-PORT-007 / SRS-PORT-011.

| Item | Assumption |
| --- | --- |
| Rust target | custom `targets/riscv32imafdc-unknown-none-elf.json` |
| ISA | RV32IMAFDC |
| ABI | ILP32D |
| Privileged architecture | Platform must document the exact privileged ISA version in use |
| Execution mode at entry | Machine mode unless the platform documents otherwise |
| Interrupt architecture | Platform-owned (CLINT/PLIC or vendor controller) |
| Platform timer | `mtime`/`mtimecmp` or vendor equivalent feeding `xPortSysTickHandler` |
| Context switch | Cooperative save/restore of integer `s0`-`s11`/`ra` and double-precision `fs0`-`fs11` |

Build with `cargo check --target targets/riscv32imafdc-unknown-none-elf.json`.
