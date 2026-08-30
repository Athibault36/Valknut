//! HPET MMIO smoke — map UC and read main counter @ 0xF0.

use crate::paging::{self, MapError, KERNEL_RW, PCD, PWT};
use crate::phys::FrameBump;

const WIN: u64 = 0xFFFF_FE00_0030_0000;

/// Map one UC page for HPET; enable counter; return (c0, c1, period_fs).
pub unsafe fn counter_smoke(
    phys_base: u64,
    pml4: u64,
    hhdm: u64,
    frames: &mut FrameBump,
) -> Option<(u64, u64, u32)> {
    let page = phys_base & !0xfff;
    match paging::map_4k(
        pml4,
        hhdm,
        frames,
        WIN,
        page,
        KERNEL_RW | PCD | PWT,
    ) {
        Ok(()) | Err(MapError::AlreadyMapped) => {}
        Err(_) => return None,
    }
    let base = WIN.wrapping_add(phys_base & 0xfff);
    // CAPS @0x00: bits 63:32 = COUNTER_CLK_PERIOD (femtoseconds).
    let caps = core::ptr::read_volatile(base as *const u64);
    let period_fs = (caps >> 32) as u32;

    // General Configuration @ 0x10: bit0 = ENABLE_CNF
    let cfg = (base + 0x10) as *mut u64;
    let mut conf = core::ptr::read_volatile(cfg);
    conf |= 1;
    core::ptr::write_volatile(cfg, conf);

    let counter = (base + 0xf0) as *const u64;
    let c0 = core::ptr::read_volatile(counter);
    for _ in 0..10_000 {
        core::hint::spin_loop();
    }
    let c1 = core::ptr::read_volatile(counter);
    Some((c0, c1, period_fs))
}
