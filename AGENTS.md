# OxideRTOS agent instructions

Follow [`CLAUDE.md`](CLAUDE.md) and `.cursor/rules/` for all OxideRTOS work.

## Authority

- StrictDoc under `reqs/` is the authoritative requirements baseline.
- Requirements are controlled under change control, not immutable.
- Requirements SHALL be committed before the implementation that cites them.
- Do not claim certification, compliance, DAL, ASIL, or SIL.

## Commit grammar

Every engineering commit uses exactly one explanatory sentence at or below an eighth-grade reading level, then immutable GitHub permalinks into committed `.sdoc` files:

```text
Prevent tasks from waking before their delay ends.

Requirement: https://github.com/dapperfu/OxideRTOS/blob/<full-commit-sha>/reqs/<file>.sdoc#Lstart-Lend
```

Administrative non-product work may use `Requirement: None`.

## Independence

Agent-authored reviews and tests are engineering evidence only. They are never independent verification.
