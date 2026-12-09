# DEVKIT-MPC5748G shared memory and ICC regions

@relation(LLR-PORT-002-04)
@relation(SRS-PORT-002)

Provisional ownership map for AMP and concurrent SMP-plus-AMP. Addresses are
assumptions from `mpc5748g-assumptions.md` until the NXP reference manual is
available.

## Shared SRAM window

| Symbol (logical) | Origin | Length | Notes |
| --- | --- | --- | --- |
| `OXIDE_MPC5748G_SHARED_BASE` | `0x40090000` | 192 KiB | Outside all private core SRAM slices |

### Sub-regions

| Offset | Size | Owner / use |
| --- | --- | --- |
| `+0x0000` | 4 KiB | Bring-up handshake (boot flags, secondary parked markers) |
| `+0x1000` | 4 KiB | Dual-z4 SMP metadata (optional; unused in 3-instance AMP) |
| `+0x2000` | 8 KiB | ICC endpoint descriptors (`OxideIccEndpoint` slots) |
| `+0x4000` | 64 KiB | ICC payload pools (byte buffers for endpoints) |
| `+0x14000` | remainder | Reserved / future ownership tables |

## ICC endpoints

Portable API: `oxideIccInit` / `oxideIccSend` / `oxideIccReceive` /
`oxideIccMarkPeerFailed` in `src/kernel/multicore.rs`.

Scaffolding endpoint names (static placement TBD when manuals confirm alignment):

| Endpoint | Producer | Consumer | Configurations |
| --- | --- | --- | --- |
| `icc_z4_to_z2` | z4 SMP domain (or z4a in 3-AMP) | z2 | z2 AMP, concurrent SMP+AMP, 3-AMP |
| `icc_z2_to_z4` | z2 | z4 domain (or z4a) | same |
| `icc_z4a_to_z4b` | z4a | z4b | 3-instance AMP only (not needed inside true SMP) |
| `icc_z4b_to_z4a` | z4b | z4a | 3-instance AMP only |

## Cache and ordering hooks

**Status: ASSUMPTION / partially BLOCKED.**

Until the MPC5748G Reference Manual confirms cache topology:

1. Treat shared ICC payload as requiring explicit ordering: `SeqCst` atomics on
   endpoint control words (already used by the portable ICC helpers).
2. Before publishing a payload, the producer shall call a port hook
   `oxide_mpc5748g_shared_store_barrier()` (stub: full system sync instruction
   placeholder in startup notes; exact `msync`/`mbar` choice BLOCKED).
3. After observing a non-zero length, the consumer shall call
   `oxide_mpc5748g_shared_load_barrier()` before reading bytes.
4. Do not place ICC control words in core-local tightly-coupled memory.

## Ownership rules

- Private SRAM slices are exclusive; other cores must not allocate there.
- Shared window writes follow the endpoint producer role only.
- Peer failure is signaled with `oxideIccMarkPeerFailed`; receivers must stop
  accepting traffic after that flag.
