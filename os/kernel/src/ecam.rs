//! ECAM config-space peek via MCFG base.

use core::sync::atomic::{AtomicU64, Ordering};

use crate::paging::{self, MapError, KERNEL_RW, PCD, PWT};
use crate::phys::FrameBump;

const WIN: u64 = 0xFFFF_FE00_0040_0000;

static MCFG_BASE: AtomicU64 = AtomicU64::new(0);

pub fn set_mcfg_base(base: u64) {
    MCFG_BASE.store(base, Ordering::Relaxed);
}

pub fn mcfg_base() -> u64 {
    MCFG_BASE.load(Ordering::Relaxed)
}

/// Map one ECAM page UC and read a 32-bit config dword.
pub unsafe fn read_u32(
    ecam_base: u64,
    bus: u8,
    device: u8,
    function: u8,
    reg: u16,
    pml4: u64,
    hhdm: u64,
    frames: &mut FrameBump,
) -> Option<u32> {
    if ecam_base == 0 {
        return None;
    }
    let off = crate::acpi::ecam_offset(bus, device, function, reg);
    let phys = ecam_base.wrapping_add(off);
    let page = phys & !0xfff;
    // Unique window per 4KiB ECAM page — avoid AlreadyMapped collisions across BDFs.
    let slot = (page >> 12) & 0xff;
    let win = WIN.wrapping_add(slot * 0x1000);
    match paging::map_4k(pml4, hhdm, frames, win, page, KERNEL_RW | PCD | PWT) {
        Ok(()) | Err(MapError::AlreadyMapped) => {}
        Err(_) => return None,
    }
    let virt = win.wrapping_add(phys & 0xfff);
    let id = core::ptr::read_volatile(virt as *const u32);
    if id == 0xffff_ffff {
        return None;
    }
    Some(id)
}

pub unsafe fn peek_host_bridge(
    ecam_base: u64,
    pml4: u64,
    hhdm: u64,
    frames: &mut FrameBump,
) -> Option<u32> {
    let id = read_u32(ecam_base, 0, 0, 0, 0, pml4, hhdm, frames)?;
    if id == 0 {
        None
    } else {
        Some(id)
    }
}
