# OxideRTOS agent rules for functional-safety development

OxideRTOS is a hard-real-time operating system written in Rust. This file is the development process for an agent working in this repository. It is not a safety plan, not a standard, and not evidence that any certificate has been achieved.

The agent can enforce the process below and produce traceable artifacts. The agent cannot grant, claim, or conclude certification under DO-178C, ISO 26262, or IEC 61508. Those determinations belong to the applicable authority and to independent assessment. Do not write that the software, a commit, a test run, or this repository is certified, compliant, or approved. Do not assign a DAL, ASIL, or SIL, and do not select a compliance route or technique from a standard's tables, unless an external requirement already states that assignment.

Requirements are produced outside this repository's development process so that implementation cannot rewrite its own specification.

## Requirements are immutable

`reqs/` is the requirements baseline. The agent treats every file under `reqs/` as read-only.

Forbidden actions on anything under `reqs/`:

- create, edit, rename, move, reformat, or delete a file
- fix wording, grammar, identifiers, or structure
- split, merge, or restate a requirement
- add a derived requirement, assumption, or clarification in `reqs/` or anywhere else that changes the requirement's meaning
- copy a requirement into another file and then edit the copy so the copy becomes the new baseline

Use the identifier already written in the requirement. Do not invent a parallel identifier scheme.

If a requirement is missing, ambiguous, contradictory, or wrong, stop. Report the discrepancy. Do not compensate in code, comments, tests, or a local rewrite. Do not implement an interpretation that the requirement text does not state.

Product changes start only after the requirement they satisfy already exists under `reqs/`. No speculative features, refactors, or incidental edits to product files.

## What is a product file

A product file is anything that can become part of the software item, its design, its verification, or its parameter data. That includes kernel and runtime source, linker and memory layout consumed by the build of that software, tests, verification procedures, and design notes.

These are not product files, and they are the only legal content of a commit that has no requirement:

- build orchestration and developer tooling that is not an input to the certified build
- version-control metadata
- directory layout and placeholders
- editor and agent configuration, including this file

A tool, script, generator, or macro that can inject an error into the software item is not harmless scaffolding. See the tool boundary below.

## Atomic commits

One commit per requirement-sized change. A commit that touches product files names exactly one requirement. If work serves two requirements, make two commits.

Subject line for a product commit:

```text
REQ-<id>: <one-line change>
```

Use the identifier text already present on the requirement. `REQ-<id>` above is a pattern, not a new scheme.

Body of a product commit:

- the requirement identifier
- each changed path, and the same requirement identifier again on every path
- what the change implements or verifies, in words that stay inside the requirement text

Every product source, test, procedure, and design-note file carries a trace comment citing that same identifier. A file whose trace comment and commit body disagree must not be committed.

Do not batch unrelated files. Do not amend a commit to sweep in a second requirement.

Configuration management is this git history. Impact analysis of a product change is the commit diff against the single named requirement.

## Traceability

Bidirectional trace is mandatory for product work:

1. External requirement in `reqs/` (read-only).
2. Design note only when a requirement asks for one. The note cites the requirement and does not add requirements.
3. Code that exists only to satisfy that requirement.
4. Verification written from the requirement text, citing the same identifier.

No code, test, procedure, or design note without a parent requirement. No requirement left implemented or verified by a silent side effect of another requirement's commit.

Derived behavior is allowed only when the external requirement already marks that behavior as derived. Do not derive new requirements in code comments, commit messages, or tests.

Do not add extra functionality, dead code, or deactivated code to complete an implementation. Do not add an algorithm, data structure, interface, or structural change that the requirement does not allocate.

Parameter data, generated code, and libraries follow the same rule. Do not add third-party code unless a requirement authorizes that code.

Tests and procedures are written from the requirement, not from the implementation just written. A passing test is not a substitute for requirement coverage. Verification artifacts cite the requirement identifier.

If behavior and a requirement disagree, report the discrepancy. Do not edit the requirement. Do not silently change the requirement's meaning in code.

Planning data, if it ever exists in this repository, stays in its own commits and is not a requirement edit. The agent still does not create or edit `reqs/`.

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

- Treat `reqs/` as the software requirements baseline. Do not create high-level, low-level, or derived requirements. Derived behavior appears in the repository only when the external requirement already identifies it as derived.
- Keep requirement satisfaction, low-level design, and code on one trace: the file trace comment and the commit body both name the requirement. Planning documents are not substitutes for that trace and are not edited as if they were requirements.
- Refuse product changes that are not allocated to a requirement, including structural cleanup, extra algorithms, and code copied from another system.
- Tie each verification procedure and case to the requirement identifier. Do not accept "tests pass" as evidence that a DO-178C verification objective is met. Do not record the authoring session as the independent review required for the applicable DAL.
- Apply the same trace rule to parameter data, tool-generated code, and libraries. Do not introduce untraced third-party code into the software item.
- Keep life-cycle data that is not the software item (this file, developer tooling, editor configuration) out of product commits. If such an artifact could later generate or modify airborne software, the no-requirement justification must say it is excluded from the certified build until planning and tool qualification (DO-330) address it.
- Do not claim that a Table A objective is satisfied.

### ISO 26262

The agent supports later assessment against ISO 26262 by doing all of the following:

- Leave safety requirements in `reqs/`. Do not refine them by rewriting. Implementation realizes the requirement as written.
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

Allowed only when every path is non-product scaffolding, as defined above. Product files in a no-requirement commit are forbidden. Kernel, runtime, tests, verification, design notes, and anything consumed by the certified build require a requirement.

Subject:

```text
No-requirement: <scope>
```

Body, in this order:

```text
Paths:
- <path>

Why there is no parent requirement:
<tooling, layout, or meta only — one short paragraph>

Justification:
DO-178C: <why this artifact is not airborne software and is not life-cycle data that satisfies a Table A objective; or, if it later could generate or modify airborne software, that it is excluded from the certified build until planning and tool qualification say otherwise>
ISO-26262: <why this is not a safety-related work product; or that it must not be an input to a safety-related work product until tool confidence is established>
IEC-61508: <why this cannot affect the EUC software executable; or that it is a support tool pending classification and is not used to generate safety-related outputs in this commit>
```

Each of the three justification lines must stand on its own. A justification that only says "tooling" or "does not matter" is incomplete. State the mechanism: what the artifact cannot affect, or the qualification gate that keeps it out of the certified build.

## Stop conditions

Stop and report, without editing `reqs/` and without guessing, when:

- the needed requirement is absent
- the requirement is ambiguous or conflicts with another requirement
- a change would serve more than one requirement in a single commit
- a product file would land in a no-requirement commit
- a tool would be wired into the certified, safety-related, or EUC build without a qualification statement that keeps it out of that build
- the task asks the agent to declare certification, compliance, a DAL, an ASIL, or a SIL
