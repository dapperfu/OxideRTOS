# Fault propagation analysis (engineering draft)

| Origin | Propagation path | Barrier | Residual |
| --- | --- | --- | --- |
| Invalid handle | API → kernel deref | Null/handle checks where implemented | Incomplete coverage must be closed per API |
| Stack overflow | Task → adjacent memory | Paint/hook; MPU optional | Without MPU, spatial FFI weak |
| Lost tick | Time base → delays/timers | Port tick integration tests | Physical jitter unmeasured here |
| ICC peer fail | AMP channel → app logic | `oxideIccMarkPeerFailed` | App must enter safe state |
| Priority corruption | TCB → schedule | Assertions / tests | Needs integrity strategy per ASIL/DAL process externally |

Integrator safe-state behavior is not prescribed by OxideRTOS.
