# DEVKIT-MPC5748G configuration notes

@relation(LLR-PORT-002-02)
@relation(SRS-PORT-002)

Supported software configurations for bring-up. Physical demonstration remains
owner-side / BLOCKED until hardware evidence is imported.

## Independent single-core images

Build and link each core alone:

| Make target | Core | Target JSON | Linker | Startup |
| --- | --- | --- | --- | --- |
| `devkit-mpc5748g-z4a` | z4a (boot) | `powerpc-mpc5748g-z4a-none-eabi.json` | `devkit-mpc5748g-z4a.ld` | `examples/mpc5748g/z4a_boot.s` |
| `devkit-mpc5748g-z4b` | z4b | `powerpc-mpc5748g-z4b-none-eabi.json` | `devkit-mpc5748g-z4b.ld` | `examples/mpc5748g/z4b_startup.s` |
| `devkit-mpc5748g-z2` | z2 | `powerpc-mpc5748g-z2-none-eabi.json` | `devkit-mpc5748g-z2.ld` | `examples/mpc5748g/z2_startup.s` |

`make devkit-mpc5748g` builds all three. Each image must remain independently
linked (LLR-PORT-002-01).

## Dual-z4 SMP

- Domain cores: z4a + z4b only (`oxide_isa_class` = `e200z4`).
- One shared ready-list domain is allowed only when both images are built for
  the same z4 ISA class and affinity masks stay inside `{z4a, z4b}`.
- z4a remains the boot core; z4b release is BLOCKED pending manuals
  (`mpc5748g-assumptions.md`).
- Illegal: placing a z2-affinity task into the z4 SMP domain.

## z2 AMP

- z2 runs a separate OxideRTOS instance (separate image, heap, ready list).
- Communication with z4 domain uses owned shared-memory ICC endpoints only
  (`mpc5748g-shared-memory-icc.md`).
- Refuse task migration between z2 and any z4 core (LLR-PORT-002-02).

## Concurrent SMP + AMP

- z4a/z4b operate as the SMP domain above.
- z2 operates as the AMP peer above.
- No shared scheduler state across the ISA boundary.
- Shared SRAM ownership and cache/ordering hooks apply to ICC only.

## Three-instance AMP

- Three independent images (z4a, z4b, z2), each with its own scheduler.
- Pairwise ICC endpoints in the shared region; no cross-ISA ready-list merge.
- Useful when z4b is not joined into SMP and each core is an AMP peer.

## ISA migration rule

| From | To | Allowed |
| --- | --- | --- |
| z4a | z4b | Yes (SMP affinity only) |
| z4b | z4a | Yes (SMP affinity only) |
| z4* | z2 | **No** |
| z2 | z4* | **No** |
