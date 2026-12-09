# RV32IMAC port assumptions

Requirement: SSS-PORT-004 / SRS-PORT-004.

| Item | Assumption |
| --- | --- |
| Rust target | `riscv32imac-unknown-none-elf` |
| ISA | RV32IMAC |
| ABI | ILP32 |
| Privileged architecture | Platform must document the exact privileged ISA version in use |
| Execution mode at entry | Machine mode unless the platform documents otherwise |
| Interrupt architecture | Platform-owned (CLINT/PLIC or vendor controller) |
| Platform timer | `mtime`/`mtimecmp` or vendor equivalent feeding `xPortSysTickHandler` |
| Context switch | Cooperative save/restore of `s0`-`s11` and `ra` |
| Floating point | Not preserved in the initial RV32IMAC port; use later `RV32IMAFC` / `RV32IMAFDC` requirements for FP |

An ISA string alone is not a complete RTOS port. Timer and interrupt wiring must be stated per board.
