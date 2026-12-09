# Dependent failure analysis (engineering draft)

Coupling factors that can defeat independence between software elements:

| Coupling | Example | Control |
| --- | --- | --- |
| Shared ready-state | SMP global ready structures | Multicore critical sections; affinity |
| Shared heap | Dynamic objects after start | Safety profile disables post-start heap dependence |
| Shared tick | One time base | Documented tick assumptions |
| Shared ICC buffer | AMP endpoints | Ownership + peer-failure marking |
| Common compiler | Same rustc/clang | Tool qualification gap remains open |
| Common power/clock | Platform | External to OxideRTOS |

Cascade example: corrupted TCB priority → wrong schedule → missed deadline. Detection relies on assertions, tests, and integrator monitors—not on a certified safety mechanism claim.
