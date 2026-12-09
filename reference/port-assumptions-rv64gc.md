# RV64GC port assumptions

Requirement: SSS-PORT-007 / SRS-PORT-009.

These assumptions are separate from RV32IMAC. Pointer and register width are 64 bits.

| Item | Assumption |
| --- | --- |
| Rust target | `riscv64gc-unknown-none-elf` |
| ISA | RV64GC (IMAFDC) |
| ABI | LP64D at the toolchain level; this port preserves **integer** callee-saved state only |
| Privileged architecture | Platform must document the exact privileged ISA version in use |
| Execution mode at entry | Machine mode unless the platform documents otherwise |
| Interrupt architecture | Platform-owned (CLINT/PLIC or vendor controller) |
| Platform timer | `mtime`/`mtimecmp` or vendor equivalent feeding `xPortSysTickHandler` |
| Context switch | Cooperative save/restore of `s0`-`s11` and `ra` with 64-bit loads/stores |

Floating-point callee-saved state is out of scope for SRS-PORT-009; later requirements cover FP profiles on RV32.
