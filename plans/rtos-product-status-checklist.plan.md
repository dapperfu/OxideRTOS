# OxideRTOS Product Status Checklist

## Deliverable

Create [`plans/project-status-done-and-remaining.md`](project-status-done-and-remaining.md) as a **living checklist** for engineering status plus pre-certification gap analysis **without** any compliance/certification claims.

Constraints:
- **RTOS product code only** (kernel, headers, ports, tests, examples, targets) — no agent rules, StrictDoc tooling, or rust-rules plan
- **High-level capabilities**, not per-UID inventory
- **Done** = feature-complete for that capability
- **Separate** implemented-but-unverified from not-yet-feature-complete
- Remaining work **unordered**
- **Omit** SSS out-of-scope items
- Primary hardware path: **DEVKIT-MPC5744P**
- Focus **strictly on code/verification work**, not requirements-document approval
- **Commit** the file after creation (no-requirement plan artifact)

## Document structure

1. **Purpose** — living checklist; engineering + pre-cert gap view; no compliance claims
2. **How to use** — update checkboxes as feature completeness and verification change; keep capability sections, not UID dumps
3. **Done (feature-complete)** — capabilities that exist end-to-end in product code today
4. **Implemented but unverified** — feature-present APIs/behaviors with thin or no host/HIL evidence
5. **Remaining (not feature-complete / not proven)** — unordered capability gaps for code work
6. **Primary hardware path** — DEVKIT-MPC5744P status
7. **Pre-certification gap summary** — engineering gaps only; no compliance claims

## Sources (read-only while drafting)

- Product tree: `src/`, `include/`, `tests/`, `examples/`, `targets/`
- Product commit subjects (feature-complete signal)
- Existing `@relation` markers (coverage signal, not a UID dump in the doc)

Do **not** edit `reqs/`.

## TODO

1. [x] Save this plan to the `plans/` folder
2. [x] Write `plans/project-status-done-and-remaining.md`
3. [x] Commit plan artifacts as no-requirement commits and push if a remote exists
