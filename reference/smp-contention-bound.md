# SMP multicore critical-section contention bound

## Requirement

`LLR-MC-006-01` / `SRS-MC-006`.

## Bound

Host and portable model: `oxideEnterMulticoreCritical` retries at most `OXIDE_MC_CRIT_MAX_SPINS` (1024) compare-exchange attempts, then returns failure (`pdFALSE`). It does not spin without a bound.

## Assumptions

- Contending cores eventually leave the critical section or the acquisition fails closed.
- Target ports may replace the host atomic with a hardware spinlock that respects the same documented maximum wait or a port-specific bound stated in the port assumptions file.
- This bound is an analysis assumption for hard real-time scheduling, not a measured WCET proof.
