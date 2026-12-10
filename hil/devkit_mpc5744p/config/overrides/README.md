# Alternate FreeRTOSConfig overrides

<!-- @relation(SRS-TIME-002) Alternate image for the STD-TIME-002 cooperative case. -->

Each file names **one** macro that differs from the qualified configuration.
STD cases that require an alternate image (for example `STD-TIME-002` with
`configUSE_PREEMPTION` set to 0) reference these by `CONFIG=<name>` once the
Rust build path wires that override.

v1 `make hil-build` supports `CONFIG=qualified` only. Other names fail until a
case lands that implements the matching adaptation change.
