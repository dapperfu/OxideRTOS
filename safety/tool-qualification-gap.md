# Tool qualification gap analysis (engineering draft)

| Tool | Use | Influence on executable | Qualification status |
| --- | --- | --- | --- |
| rustc 1.98.1 / nightly 1.102.0 | Compile kernel | Yes | Unqualified; needs DO-330 / ISO 26262-8 assessment before certified build |
| `/opt/e200-toolchain` clang/LLVM 24 | e200 VLE image | Yes | Unqualified; excluded from `make qualified` path |
| OpenSDA | Flash programming | Can change on-target image | Development only; not part of qualified build |
| QEMU e200 | Simulated execution | Verification only | Absent locally; unqualified if introduced |
| StrictDoc | Requirements export | No direct code generation into kernel | Process tool; still needs classification |
| AI coding agent | Authors artifacts | Can inject errors | Not a qualified tool; human review required |

Normative DO-330 / ISO 26262-8 PDFs: **BLOCKED** under `reference/`.
