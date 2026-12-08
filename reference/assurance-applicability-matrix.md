# Assurance applicability matrix (engineering draft)

Target rigor: DO-178C Level A and ISO 26262 ASIL D *objectives* as engineering targets. This document does **not** assign a DAL or ASIL to OxideRTOS and does **not** claim compliance.

Status vocabulary: `APPLICABLE` | `CONDITIONAL` | `EXTERNAL` | `DEFERRED` | `BLOCKED`.

## Cross-cutting

| Objective area | Status | Notes |
| --- | --- | --- |
| Requirements baseline under StrictDoc | APPLICABLE | `reqs/` |
| Bidirectional requirements ↔ code ↔ verification trace | APPLICABLE | `@relation`, STD Qualifies |
| Configuration management / atomic commits | APPLICABLE | one-sentence + `.sdoc` permalinks |
| Independent verification / confirmation | EXTERNAL | reviewer not designated; remains open |
| Tool qualification (compilers, flash, QEMU) | BLOCKED / CONDITIONAL | normative tool guidance PDFs absent; tools remain out of certified build |
| Physical target timing evidence | CONDITIONAL | DEVKIT owner-available; agent host has no serial device |
| QEMU e200 evidence | BLOCKED | `/projects/qemu` absent |
| System hazard analysis / item definition | EXTERNAL | no invented airbag/aircraft allocation |
| Software FMEA / FTA / FFI drafts | APPLICABLE | engineering drafts in-repo, not independent |
| WCET / stack / schedulability analysis | APPLICABLE | architecture/config specific; no universal µs claims |
| Formal methods (DO-333) | CONDITIONAL / BLOCKED | DO-333 PDF absent; selective model checking may proceed as engineering aid |
| MC/DC structural coverage | APPLICABLE as objective | tooling limits must be stated honestly |

## DO-178C (Level A rigor target)

Normative text: **BLOCKED** — DO-178C not present under `reference/`.

| Area | Status without normative PDF |
| --- | --- |
| Table A software planning objectives | BLOCKED for clause-accurate assessment |
| High-level / low-level requirements process | APPLICABLE as project process (SSS/SRS/LLR) |
| Verification against requirements | APPLICABLE |
| Traceability | APPLICABLE |
| Independence | EXTERNAL / open |
| Tool qualification (DO-330) | BLOCKED for clause-accurate assessment |

## ISO 26262 (ASIL D rigor target)

Normative text: **BLOCKED** — ISO 26262 parts not present under `reference/`.

| Area | Status without normative PDF |
| --- | --- |
| Part 6 software product development practices | APPLICABLE as engineering practice |
| Part 8 supporting processes / CM / tools | CONDITIONAL; tool confidence BLOCKED for clause citation |
| Part 9 analyses | APPLICABLE as engineering drafts |
| Part 11 semiconductor considerations | EXTERNAL / CONDITIONAL to platform integrator |
| Confirmation measures / assessment | EXTERNAL / open |

## Project safety assumptions (non-certified)

- OxideRTOS is a reusable RTOS software item, not a complete automotive or airborne system.
- Integrators supply item definition, HARA, safety goals and safe states.
- Safety-oriented kernel profile prefers static allocation, fixed-priority scheduling and bounded kernel work.
- Hardware lockstep counts as one logical core.
