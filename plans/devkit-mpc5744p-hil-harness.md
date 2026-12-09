# DEVKIT-MPC5744P HIL Harness

## Defaults locked

| Decision | Choice |
|----------|--------|
| Scope | Scaffold + one first case: `STD-TIME-001` |
| Board language | Rust `no_std` |
| Evidence | STP four GPIO channels only; no UART |
| Analyzer | Saleae-class 4+ channel; v1 human-scored from saved captures |
| Layout | `hil/devkit_mpc5744p/` apps; `hil/results/<UID>/` gitignored |
| Make | `make hil-build UID=...` / `make hil-flash UID=...` |
| Configs | Qualified by default; named alternate override mechanism in scaffold |
| Host dry-run | Board-only for v1 |
| Tooling | e200 clang / OpenSDA development-only; not wired into `make qualified` |
| Full STD suite | Out of scope |

## TODO

1. [x] Save this plan to `plans/devkit-mpc5744p-hil-harness.md`
2. [x] Create `hil/` scaffold (README, pinmap, results gitignore, common helpers, Make targets)
3. [x] Implement `STD-TIME-001` case app (`UID=STD-TIME-001`) under `SRS-TIME-001`
4. [ ] Update `plans/project-status-done-and-remaining.md` HIL checkboxes

## Non-goals

- Full STD suite, analyzer auto-scoring, UART, host fake-HIL
- Tool qualification of e200 clang or OpenSDA
- Certification or compliance claims
