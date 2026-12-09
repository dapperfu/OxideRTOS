# RV32IMAFC port assumptions

Requirement: SSS-PORT-007 / SRS-PORT-010.

| Item | Assumption |
| --- | --- |
| Rust target | `riscv32imafc-unknown-none-elf` |
| ISA | RV32IMAFC |
| ABI | ILP32F |
| Privileged architecture | Platform must document the exact privileged ISA version in use |
| Execution mode at entry | Machine mode unless the platform documents otherwise |
| Interrupt architecture | Platform-owned (CLINT/PLIC or vendor controller) |
| Platform timer | `mtime`/`mtimecmp` or vendor equivalent feeding `xPortSysTickHandler` |
| Context switch | Cooperative save/restore of integer `s0`-`s11`/`ra` and single-precision `fs0`-`fs11` |

Double-precision FP is out of scope; use the RV32IMAFDC port for that profile.
