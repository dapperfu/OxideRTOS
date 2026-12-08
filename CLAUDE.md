# OxideRTOS agent rules for functional-safety development

OxideRTOS is a hard-real-time operating system written in Rust. This file is the development process for an agent working in this repository. It is not a safety plan, not a standard, and not evidence that any certificate has been achieved.

The agent can enforce the process below and produce traceable artifacts. The agent cannot grant, claim, or conclude certification under DO-178C, ISO 26262, or IEC 61508. Those determinations belong to the applicable authority and to independent assessment. Do not write that the software, a commit, a test run, or this repository is certified, compliant, or approved. Do not assign a DAL, ASIL, or SIL, and do not select a compliance route or technique from a standard's tables, unless an external requirement already states that assignment.

Requirements live under `reqs/` in StrictDoc and are controlled under configuration management. They are not immutable.

## Requirements are controlled

`reqs/` is the authoritative requirements baseline. The agent may create, correct, decompose and maintain requirements when product work needs them.

All requirements changes SHALL follow:

- requirements-first development (requirements committed before implementation)
- impact analysis against existing parents and verification
- permanent UIDs (do not invent a parallel identifier scheme; do not silently reuse retired UIDs)
- bidirectional parent/child and Qualifies relationships
- project requirements grammar (`shall`, one obligation, measurable limits, qualification method)

Forbidden:

- inventing system-level hazards, DAL/ASIL/SIL assignments, or application safe states not already allocated
- writing requirements that only describe existing code to obtain artificial coverage
- implementing behavior that the committed requirements do not allocate
- editing a requirement's meaning in code, comments, or tests instead of revising `reqs/` first

If a needed requirement is ambiguous or conflicts with another requirement after analysis, stop and report. Do not guess.

Product changes start only after the requirement they satisfy already exists in the Git parent of the implementation commit.

## What is a product file

A product file is anything that can become part of the software item, its design, its verification, or its parameter data. That includes kernel and runtime source, linker and memory layout consumed by the build of that software, tests, verification procedures, and design notes.

These are not product files, and they are the only legal content of a commit that has no requirement:

- build orchestration and developer tooling that is not an input to the certified build
- version-control metadata
- directory layout and placeholders
- editor and agent configuration, including this file

A tool, script, generator, or macro that can inject an error into the software item is not harmless scaffolding. See the tool boundary below.

## Atomic commits

One commit per logically complete engineering change. Include every file needed for that change. Unrelated formatting, refactoring and feature work stay in separate commits.

Requirements commits SHALL land before the implementation commits that cite them.

Every engineering commit message SHALL contain exactly one explanatory sentence at or below an eighth-grade reading level, then direct requirement hyperlinks:

```text
Prevent tasks from waking before their delay ends.

Requirement: https://github.com/dapperfu/OxideRTOS/blob/<full-commit-sha>/reqs/srs/cap_tasks.sdoc#L120-L138
```

Multiple `Requirement:` lines are allowed when one change completes more than one requirement. Links SHALL be immutable GitHub permalinks into committed `.sdoc` files that cover the UID and STATEMENT. Newly introduced root requirements may identify their own UIDs as a bootstrap exception in the requirements-creation commit.

Administrative non-product commits may use:

```text
Record the current project status.

Requirement: None
```

Every product source, test, procedure and design-note file carries a trace comment citing the applicable identifier. A file whose trace comment and commit links disagree must not be committed.

Do not amend shared history. Push each completed atomic commit to the authorized remote when one exists.

Configuration management is this git history. Impact analysis of a product change is the commit diff against the linked requirements.

## Traceability

Bidirectional trace is mandatory for product work:

1. Requirement in `reqs/` (StrictDoc), committed first.
2. Design note only when a requirement asks for one. The note cites the requirement and does not invent requirements.
3. Code that exists only to satisfy that requirement.
4. Verification written from the requirement text, citing the same identifier.

No code, test, procedure, or design note without a parent requirement. No requirement left implemented or verified by a silent side effect of another requirement's commit.

Derived behavior is allowed only when a committed requirement identifies that behavior as derived. Do not derive new requirements only in code comments, commit messages, or tests.

Do not add extra functionality, dead code, or deactivated code to complete an implementation. Do not add an algorithm, data structure, interface, or structural change that the requirement does not allocate.

Parameter data, generated code, and libraries follow the same rule. Do not add third-party code unless a requirement authorizes that code.

Tests and procedures are written from the requirement, not from the implementation just written. A passing test is not a substitute for requirement coverage. Verification artifacts cite the requirement identifier.

If behavior and a requirement disagree, revise the requirements under change control first, or stop and report. Do not silently change the requirement's meaning in code.

Planning data under `plans/` stays in its own commits. Agent-authored work is never independent verification.

## Independence

The session that authors a product artifact does not record itself as the independent reviewer, verifier, or assessor. DO-178C independence for the applicable DAL, ISO 26262 confirmation measures, and IEC 61508 independence for the applicable SIL require a separate person or organization. The agent does not sign verification, confirmation, assessment, or safety-case conclusions.

Work products the agent may draft (code, tests, trace lines in commits) stay distinct from a safety case. The agent does not author a safety-case conclusion.

## Tool boundary

Model output is unverified proposal text. The agent is not a qualified development or verification tool under DO-330, ISO 26262-8 tool confidence, or IEC 61508-3 tool classification. Humans review anything that enters a certification data pack.

Do not describe a script, macro, generator, or model as qualified, and do not raise tool confidence by assertion.

If a commit adds a tool that can inject an error into the airborne software, the safety-related software, or the EUC software executable:

- the commit message states that the tool needs qualification or offline assessment before use on that build
- the commit does not wire the tool into that build
- the commit does not present tool output as certified life-cycle data

## Shared controls, by standard

The rules above apply to every standard named here. The sections below are the additional agent duties that map to each standard's objectives. They are duties, not a copy of the standards, and not a claim that the objectives are satisfied.

### DO-178C

The agent supports later assessment against DO-178C objectives by doing all of the following:

- Treat `reqs/` as the software requirements baseline under change control. Create or revise requirements when allocated work needs them; commit those requirements before implementation. Derived behavior appears in the repository only when a committed requirement identifies it as derived.
- Keep requirement satisfaction, low-level design, and code on one trace: the file trace comment and the commit body both name the requirement. Planning documents are not substitutes for that trace and are not edited as if they were requirements.
- Refuse product changes that are not allocated to a requirement, including structural cleanup, extra algorithms, and code copied from another system.
- Tie each verification procedure and case to the requirement identifier. Do not accept "tests pass" as evidence that a DO-178C verification objective is met. Do not record the authoring session as the independent review required for the applicable DAL.
- Apply the same trace rule to parameter data, tool-generated code, and libraries. Do not introduce untraced third-party code into the software item.
- Keep life-cycle data that is not the software item (this file, developer tooling, editor configuration) out of product commits. If such an artifact could later generate or modify airborne software, the no-requirement justification must say it is excluded from the certified build until planning and tool qualification (DO-330) address it.
- Do not claim that a Table A objective is satisfied.

### ISO 26262

The agent supports later assessment against ISO 26262 by doing all of the following:

- Keep safety requirements in `reqs/` under change control. Refine them only through requirements commits before matching implementation. Implementation realizes the committed requirement text.
- Trace each software unit and its verification specification to the parent safety requirement, so Part 6 development and Part 8 change and configuration management can be reconstructed from the commit.
- Do not add behavior that can violate freedom from interference, timing, or resource usage unless a requirement specifies that property and the commit is limited to it.
- Keep one requirement per commit so impact analysis is the diff.
- When a commit adds a generator, macro, or script that would be used on safety-related software, state the tool-qualification need. Do not describe the tool as already meeting a tool confidence level.
- Keep drafted code, tests, and commit trace records distinct from the safety case. Do not write a safety-case conclusion or assign an ASIL.
- A no-requirement commit must state why the artifact is not a safety-related work product, or why it must not become an input to one until tool confidence is established.

### IEC 61508

The agent supports later assessment against IEC 61508 by doing all of the following:

- Follow the order the external requirements imply: specification before design and code, verification against that specification. Do not design or code ahead of a requirement.
- Change safety-related software only in requirement-scoped commits. Do not restructure it opportunistically.
- Carry the requirement identifier on coding and integration changes so modification and impact analysis can be reconstructed from git.
- Do not sign verification or assessment records as an independent person or organization.
- In a no-requirement justification, classify the support tool: either it cannot influence the EUC software executable, or it can and therefore needs offline assessment before it is used on the safety-related build. Do not use a pending tool to generate outputs of that build in the same commit.
- Do not select a SIL, a route (1s, 2s, or 3s), or a technique from the standard's tables unless a requirement already states it.
- Do not claim that a Part 3 objective is satisfied.

## No-requirement commits

Allowed only when every path is non-product scaffolding, as defined above. Product files in a no-requirement commit are forbidden. Kernel, runtime, tests, verification procedures, design notes, and anything consumed by the certified build require a requirement.

```text
Record the current project status.

Requirement: None
```

When a no-requirement commit adds a tool that could later inject errors into a certified or safety-related build, the commit body or accompanying engineering note SHALL state that the tool stays out of that build until qualification or offline assessment addresses it.

## Stop conditions

Stop and report, without guessing, when:

- a needed requirement remains ambiguous or conflicts with another requirement after analysis
- a product file would land in a no-requirement commit
- a tool would be wired into the certified, safety-related, or EUC build without a qualification statement that keeps it out of that build
- the task asks the agent to declare certification, compliance, a DAL, an ASIL, or a SIL

When a needed requirement is absent, create and commit it under change control before implementation. Do not invent hazards or assurance levels.

# Requirements-Based Software Development Standard

## 1. Purpose and governing standards

All software shall be developed using a requirements-driven lifecycle consistent with the principles of:

- **DO-178C:** Airborne software design assurance. Software levels A through E establish the required engineering rigor based on the consequences of software failure. Level A represents catastrophic failure conditions.
- **ISO 26262:** Automotive functional safety. Automotive Safety Integrity Levels (ASIL) A through D establish safety requirements based on severity, exposure and controllability. ASIL D represents the highest integrity level.
- **MIL-STD-498:** Software development, requirements specification, documentation, qualification and bidirectional traceability.
- **StrictDoc:** The authoritative requirements management and traceability system.

Compliance with this development standard does not independently constitute product certification.

## 2. Development lifecycle

| ID | Requirement |
|---|---|
| DEV-001 | The project shall define its scope, operational environment and intended functionality before implementation. |
| DEV-002 | The project shall establish its safety objectives, hazards and applicable assurance levels. |
| DEV-003 | The project shall establish development, verification, configuration management and quality assurance plans. |
| DEV-004 | Stakeholder requirements shall be decomposed into system, high-level software and low-level software requirements. |
| DEV-005 | The software architecture shall satisfy the allocated software requirements. |
| DEV-006 | Requirements shall be reviewed and approved before their implementation. |
| DEV-007 | Software shall be implemented exclusively against approved requirements. |
| DEV-008 | Each implemented requirement shall be independently verified. |
| DEV-009 | The integrated software shall be validated against its intended operational requirements. |
| DEV-010 | Each release shall establish a reproducible configuration baseline containing software, requirements and verification evidence. |

## 3. Requirements grammar

Requirements shall follow MIL-STD-498 and DI-IPSC-81433 specification principles.

**Grammar:** `[Subject] shall [required behavior] [under specified conditions] [within measurable limits].`

| ID | Requirement |
|---|---|
| REQ-001 | Each requirement shall possess a permanent, project-unique identifier. |
| REQ-002 | Each requirement shall use the word `shall` to identify mandatory behavior. |
| REQ-003 | Each requirement shall specify one independently verifiable obligation. |
| REQ-004 | Each requirement shall be unambiguous, feasible, consistent and objectively verifiable. |
| REQ-005 | Each requirement shall specify applicable conditions, units, limits and tolerances. |
| REQ-006 | Each requirement shall identify its qualification method: test, demonstration, inspection, analysis or special qualification. |
| REQ-007 | Each derived requirement shall include its derivation rationale and receive appropriate approval. |

**Unacceptable:** The scheduler should run quickly.

**Acceptable:** The scheduler shall complete a context switch within 10 microseconds under the specified operating conditions.

## 4. StrictDoc and bidirectional traceability

| ID | Requirement |
|---|---|
| TRC-001 | All authoritative requirements shall reside in version-controlled StrictDoc `.sdoc` files. |
| TRC-002 | Each non-root requirement shall trace to its parent requirement or approved derivation rationale. |
| TRC-003 | Each source code element shall trace directly to the low-level requirement or requirements it implements. |
| TRC-004 | Each executable source statement shall be covered by an applicable requirement trace. |
| TRC-005 | Each verification procedure shall trace directly to the requirements it verifies. |
| TRC-006 | Each verification result shall identify its test, requirement and tested software revision. |
| TRC-007 | Source code shall use StrictDoc function, element, line or range markers to establish precise traceability. |
| TRC-008 | File-level traceability alone shall not satisfy implementation traceability. |
| TRC-009 | Continuous integration shall reject unresolved, missing, obsolete or orphaned traceability relationships. |

The required bidirectional traceability chain is:

`Stakeholder ↔ System ↔ HLR ↔ LLR ↔ Source Code ↔ Verification ↔ Results`

Example Rust source annotation:

`/// @relation(LLR-SCHED-004)`

Additional functionality shall require an approved requirement before implementation.

## 5. Configuration management and atomic commits

| ID | Requirement |
|---|---|
| SCM-001 | Each Git commit shall represent one atomic, logically complete engineering change. |
| SCM-002 | All files necessary to complete an atomic change shall be committed together. |
| SCM-003 | Unrelated changes shall be committed separately. |
| SCM-004 | Each commit message shall contain exactly one explanatory sentence written at or below an eighth-grade reading level. |
| SCM-005 | Each commit message shall contain a direct hyperlink to every requirement affected by the change. |
| SCM-006 | Requirement hyperlinks shall resolve to specific, versioned requirement records rather than general document pages. |
| SCM-007 | Each implementation commit shall maintain successful builds, valid traceability and applicable verification results. |
| SCM-008 | Approved baseline history shall be preserved. |

Required commit message format:

```
Prevent tasks from waking before their delay ends.

Requirement: https://github.com/dapperfu/OxideRTOS/blob/<full-commit-sha>/reqs/srs/cap_tasks.sdoc#L120-L138
```

Requirement hyperlinks SHALL be immutable GitHub permalinks into committed `.sdoc` files. Commit links are metadata and do not count as explanatory sentences.

## 6. Verification and release acceptance

| ID | Requirement |
|---|---|
| VER-001 | Verification procedures shall be derived from requirements rather than implementation behavior. |
| VER-002 | Verification shall address nominal operation, boundary conditions, abnormal inputs and applicable failure conditions. |
| VER-003 | Verification shall establish structural code coverage appropriate to the selected assurance level. |
| VER-004 | Hard real-time requirements shall be verified against worst-case timing, interrupt latency, resource utilization and scheduling constraints on representative target hardware. |
| VER-005 | Unsafe Rust, assembly, external dependencies and compiler-generated behavior shall receive verification appropriate to their safety impact. |
| VER-006 | Verification independence and tool qualification shall satisfy applicable assurance objectives. |
| VER-007 | Each identified defect shall be recorded, traced, corrected and subjected to regression verification. |
| VER-008 | Releases shall require complete traceability, accepted verification results, resolved or formally dispositioned anomalies and documented approval. |

## 7. Continuous integration acceptance gates

- 100% of applicable requirements shall have verification evidence.
- 100% of executable source code shall have requirement traceability.
- Zero unresolved traceability links shall exist.
- Zero unauthorized functionality shall exist.
- Zero unapproved deviations shall exist.
- All applicable tests and assurance-level coverage objectives shall pass.
- All commit messages shall satisfy SCM-004 through SCM-006.

These requirements shall apply equally to human developers, AI coding agents and automated code generation tools.

## 8. Governing references

- [RTCA DO-178C](https://www.rtca.org/do-178/)
- [ISO 26262:2018](https://www.iso.org/publication/PUB200262.html)
- [ISO 26262-6: Software Development](https://www.iso.org/standard/68388.html)
- [MIL-STD-498 Software Requirements Specification, DI-IPSC-81433](https://github.com/bradfa/MIL-STD-498/blob/master/SRS.html.md)
- [StrictDoc User Guide](https://strictdoc.readthedocs.io/en/latest/latest/docs/strictdoc_01_user_guide.sdoc-PDF.html)

