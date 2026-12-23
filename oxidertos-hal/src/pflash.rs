//! Platform flash controller (PFLASH) and SRAM controller (PRAMC) set-up, as NXP's memory_config_*.

use crate::reg::Block;

const PFLASH: Block = Block(0xFC03_0000);
const PRAMC: Block = Block(0xFC02_0000);
const PFCR1: usize = 0x00;
const PFCR3: usize = 0x08;
const PFAPR: usize = 0x0C;
const PRCR1: usize = 0x00;

/// PFCR1 for 16 MHz: 1 wait state, pipelined, instruction prefetch, line buffers.
pub const PFCR1_16MHZ: u32 = 0x0015_2117;
/// PFCR1 for 160 MHz: 4 wait states, otherwise as PFCR1_16MHZ.
pub const PFCR1_160MHZ: u32 = 0x0015_2417;
const PFCR3_BASIC: u32 = 0x0000_0000;
const PFAPR_BASIC: u32 = 0xFFFF_FFFF;

/// NXP's mem_write_code_vle: `e_stw r3,0(r4)`, `mbar`, `se_blr; se_blr`, run from SRAM.
#[repr(align(4))]
struct RamCode(#[allow(dead_code)] [u32; 3]);
static mut MEM_WRITE_CODE: RamCode = RamCode([0x5464_0000, 0x7C00_06AC, 0x0004_0004]);

/// Purpose: Write a flash controller register from code in SRAM.
/// Rationale: Changing PFLASH attributes while fetching from flash is not allowed, so NXP stores
///   through a three-instruction routine in RAM; this calls the same instructions the same way.
/// Assumptions: .data is in SRAM and executable (no MPU set-up forbids it).
fn write_from_ram(value: u32, addr: usize) {
    // SAFETY: MEM_WRITE_CODE holds valid VLE code that stores r3 at r4 and returns; it is only read.
    unsafe {
        core::arch::asm!("mbar");
        let f: extern "C" fn(u32, usize) = core::mem::transmute(core::ptr::addr_of!(MEM_WRITE_CODE));
        f(value, addr);
    }
}

/// Purpose: NXP's memory_config_16mhz / memory_config_160mhz: PFCR1, PFCR3, PFAPR, then PRAMC PRCR1.
/// Reference: DEVKIT-MPC5744P-Examples basics/Hello_World/src/platform_inits.c
/// Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
pub fn memory_config(pfcr1: u32) {
    write_from_ram(pfcr1, PFLASH.0 + PFCR1);
    write_from_ram(PFCR3_BASIC, PFLASH.0 + PFCR3);
    write_from_ram(PFAPR_BASIC, PFLASH.0 + PFAPR);
    PRAMC.w32(PRCR1, 0);
}
