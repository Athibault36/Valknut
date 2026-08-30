//! Minimal ACPI RSDP → RSDT → MADT smoke.

use crate::paging::{self, MapError, KERNEL_RW, PCD, PWT};
use crate::phys::FrameBump;

const WIN_BASE: u64 = 0xFFFF_FE00_0010_0000;
const WIN_STRIDE: u64 = 0x1000;

unsafe fn map_uc(
    pml4: u64,
    hhdm: u64,
    frames: &mut FrameBump,
    phys: u64,
    slot: u64,
) -> Result<u64, MapError> {
    let page = phys & !0xfff;
    let off = phys & 0xfff;
    let win = WIN_BASE.wrapping_add(slot.wrapping_mul(WIN_STRIDE));
    match paging::map_4k(
        pml4,
        hhdm,
        frames,
        win,
        page,
        KERNEL_RW | PCD | PWT,
    ) {
        Ok(()) | Err(MapError::AlreadyMapped) => Ok(win.wrapping_add(off)),
        Err(e) => Err(e),
    }
}

fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |a, &b| a.wrapping_add(b))
}

/// MADT smoke result: local APIC MMIO base + counts.
#[derive(Clone, Copy, Debug)]
pub struct MadtInfo {
    pub lapic_phys: u32,
    pub cpu_n: u32,
    pub ioapic_phys: Option<u32>,
}

/// Minimal FADT smoke (signature FACP).
#[derive(Clone, Copy, Debug)]
pub struct FadtInfo {
    pub length: u32,
    pub pm1a_evt_blk: u32,
    pub dsdt_phys: u32,
}

unsafe fn map_and_check_table(
    pml4: u64,
    hhdm: u64,
    frames: &mut FrameBump,
    table_phys: u64,
    slot: u64,
    want_sig: &[u8; 4],
) -> Option<(u64, usize)> {
    let table = map_uc(pml4, hhdm, frames, table_phys, slot).ok()?;
    let tsig = core::slice::from_raw_parts(table as *const u8, 4);
    if tsig != want_sig {
        return None;
    }
    let madt_len = core::ptr::read_unaligned((table as *const u8).add(4) as *const u32) as usize;
    let avail = 4096 - (table_phys as usize & 0xfff);
    let bytes = core::slice::from_raw_parts(table as *const u8, madt_len.min(avail));
    if checksum(bytes) != 0 {
        return None;
    }
    Some((table, madt_len.min(avail)))
}

/// Walk RSDT for FACP; returns length + PM1a_EVT_BLK (@56).
pub unsafe fn find_fadt(
    rsdp_phys: u64,
    pml4: u64,
    hhdm: u64,
    frames: &mut FrameBump,
) -> Option<FadtInfo> {
    let rsdp = map_uc(pml4, hhdm, frames, rsdp_phys, 0).ok()?;
    if core::slice::from_raw_parts(rsdp as *const u8, 8) != b"RSD PTR " {
        return None;
    }
    let rsdt_phys = core::ptr::read_unaligned((rsdp as *const u8).add(16) as *const u32) as u64;
    let rsdt = map_uc(pml4, hhdm, frames, rsdt_phys, 1).ok()?;
    if core::slice::from_raw_parts(rsdt as *const u8, 4) != b"RSDT" {
        return None;
    }
    let length = core::ptr::read_unaligned((rsdt as *const u8).add(4) as *const u32) as usize;
    if length < 36 {
        return None;
    }
    let n = length.saturating_sub(36) / 4;
    let entries = (rsdt as *const u8).add(36) as *const u32;
    for i in 0..n {
        let table_phys = core::ptr::read_unaligned(entries.add(i)) as u64;
        let slot = 20 + i as u64; // avoid colliding with MADT window slots
        if slot > 40 {
            break;
        }
        if let Some((table, avail)) =
            map_and_check_table(pml4, hhdm, frames, table_phys, slot, b"FACP")
        {
            if avail < 60 {
                return None;
            }
            let len =
                core::ptr::read_unaligned((table as *const u8).add(4) as *const u32);
            let dsdt =
                core::ptr::read_unaligned((table as *const u8).add(40) as *const u32);
            let pm1a =
                core::ptr::read_unaligned((table as *const u8).add(56) as *const u32);
            return Some(FadtInfo {
                length: len,
                pm1a_evt_blk: pm1a,
                dsdt_phys: dsdt,
            });
        }
    }
    None
}

/// Map DSDT at FADT.dsdt_phys; verify signature `DSDT` (+ checksum if table fits in one page).
pub unsafe fn check_dsdt(
    dsdt_phys: u32,
    pml4: u64,
    hhdm: u64,
    frames: &mut FrameBump,
) -> Option<u32> {
    if dsdt_phys == 0 {
        return None;
    }
    let table = map_uc(pml4, hhdm, frames, dsdt_phys as u64, 41).ok()?;
    let sig = core::slice::from_raw_parts(table as *const u8, 4);
    if sig != b"DSDT" {
        return None;
    }
    let len = core::ptr::read_unaligned((table as *const u8).add(4) as *const u32);
    let avail = 4096 - (dsdt_phys as usize & 0xfff);
    if (len as usize) <= avail {
        let bytes = core::slice::from_raw_parts(table as *const u8, len as usize);
        if checksum(bytes) != 0 {
            return None;
        }
    }
    // Multi-page DSDT: signature alone is enough for this smoke.
    Some(len)
}

/// Find HPET table via RSDT; return GAS address field (MMIO base).
pub unsafe fn find_hpet(
    rsdp_phys: u64,
    pml4: u64,
    hhdm: u64,
    frames: &mut FrameBump,
) -> Option<u64> {
    let rsdp = map_uc(pml4, hhdm, frames, rsdp_phys, 0).ok()?;
    if core::slice::from_raw_parts(rsdp as *const u8, 8) != b"RSD PTR " {
        return None;
    }
    let rsdt_phys = core::ptr::read_unaligned((rsdp as *const u8).add(16) as *const u32) as u64;
    let rsdt = map_uc(pml4, hhdm, frames, rsdt_phys, 1).ok()?;
    if core::slice::from_raw_parts(rsdt as *const u8, 4) != b"RSDT" {
        return None;
    }
    let length = core::ptr::read_unaligned((rsdt as *const u8).add(4) as *const u32) as usize;
    if length < 36 {
        return None;
    }
    let n = length.saturating_sub(36) / 4;
    let entries = (rsdt as *const u8).add(36) as *const u32;
    for i in 0..n {
        let table_phys = core::ptr::read_unaligned(entries.add(i)) as u64;
        let slot = 42 + i as u64;
        if slot > 60 {
            break;
        }
        if let Some((table, avail)) =
            map_and_check_table(pml4, hhdm, frames, table_phys, slot, b"HPET")
        {
            if avail < 52 {
                return None;
            }
            let addr = core::ptr::read_unaligned((table as *const u8).add(44) as *const u64);
            return Some(addr);
        }
    }
    None
}

/// Find MCFG via RSDT; returns table phys + first allocation base if present.
pub unsafe fn find_mcfg(
    rsdp_phys: u64,
    pml4: u64,
    hhdm: u64,
    frames: &mut FrameBump,
) -> Option<(u64, u64)> {
    let rsdp = map_uc(pml4, hhdm, frames, rsdp_phys, 0).ok()?;
    if core::slice::from_raw_parts(rsdp as *const u8, 8) != b"RSD PTR " {
        return None;
    }
    let rsdt_phys = core::ptr::read_unaligned((rsdp as *const u8).add(16) as *const u32) as u64;
    let rsdt = map_uc(pml4, hhdm, frames, rsdt_phys, 1).ok()?;
    if core::slice::from_raw_parts(rsdt as *const u8, 4) != b"RSDT" {
        return None;
    }
    let length = core::ptr::read_unaligned((rsdt as *const u8).add(4) as *const u32) as usize;
    if length < 36 {
        return None;
    }
    let n = length.saturating_sub(36) / 4;
    let entries = (rsdt as *const u8).add(36) as *const u32;
    for i in 0..n {
        let table_phys = core::ptr::read_unaligned(entries.add(i)) as u64;
        let slot = 62 + i as u64;
        if slot > 80 {
            break;
        }
        if let Some((table, avail)) =
            map_and_check_table(pml4, hhdm, frames, table_phys, slot, b"MCFG")
        {
            if avail < 52 {
                return Some((table_phys, 0));
            }
            let base = core::ptr::read_unaligned((table as *const u8).add(44) as *const u64);
            return Some((table_phys, base));
        }
    }
    None
}

/// ECAM offset for (bus, device, function, register).
pub fn ecam_offset(bus: u8, device: u8, function: u8, reg: u16) -> u64 {
    ((bus as u64) << 20)
        | ((device as u64 & 0x1f) << 15)
        | ((function as u64 & 0x7) << 12)
        | (reg as u64 & 0xffc)
}

/// Locate MADT via RSDP→RSDT (ACPI 1.0 path; QEMU often reports RSDP rev 0).
pub unsafe fn find_madt(
    rsdp_phys: u64,
    pml4: u64,
    hhdm: u64,
    frames: &mut FrameBump,
) -> Option<MadtInfo> {
    let rsdp = map_uc(pml4, hhdm, frames, rsdp_phys, 0).ok()?;
    let sig = core::slice::from_raw_parts(rsdp as *const u8, 8);
    if sig != b"RSD PTR " {
        return None;
    }
    let rsdt_phys = core::ptr::read_unaligned((rsdp as *const u8).add(16) as *const u32) as u64;

    let rsdt = map_uc(pml4, hhdm, frames, rsdt_phys, 1).ok()?;
    let hdr_sig = core::slice::from_raw_parts(rsdt as *const u8, 4);
    if hdr_sig != b"RSDT" {
        return None;
    }
    let length = core::ptr::read_unaligned((rsdt as *const u8).add(4) as *const u32) as usize;
    if length < 36 || length > 4096 {
        return None;
    }
    let avail_rsdt = 4096 - (rsdt_phys as usize & 0xfff);
    let bytes = core::slice::from_raw_parts(rsdt as *const u8, length.min(avail_rsdt));
    if checksum(bytes) != 0 {
        return None;
    }

    let entry_bytes = length.saturating_sub(36);
    let n = entry_bytes / 4;
    let entries = (rsdt as *const u8).add(36) as *const u32;
    for i in 0..n {
        let table_phys = core::ptr::read_unaligned(entries.add(i)) as u64;
        let slot = 2 + i as u64;
        if slot > 16 {
            break;
        }
        let table = match map_uc(pml4, hhdm, frames, table_phys, slot) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let tsig = core::slice::from_raw_parts(table as *const u8, 4);
        if tsig != b"APIC" {
            continue;
        }
        let madt_len =
            core::ptr::read_unaligned((table as *const u8).add(4) as *const u32) as usize;
        let avail = 4096 - (table_phys as usize & 0xfff);
        let madt_bytes = core::slice::from_raw_parts(table as *const u8, madt_len.min(avail));
        if checksum(madt_bytes) != 0 {
            return None;
        }
        // Header 36 + local_apic_address @36 + flags @40; entries start @44.
        let lapic = core::ptr::read_unaligned((table as *const u8).add(36) as *const u32);
        let mut cpu_n = 0u32;
        let mut ioapic_phys: Option<u32> = None;
        let mut off = 44usize;
        let end = madt_len.min(avail);
        while off + 2 <= end {
            let etype = *((table as *const u8).add(off));
            let elen = *((table as *const u8).add(off + 1)) as usize;
            if elen < 2 {
                break;
            }
            if etype == 0 {
                // Local APIC: flags at +4 (u32), bit0 = enabled.
                if off + 8 <= end {
                    let flags =
                        core::ptr::read_unaligned((table as *const u8).add(off + 4) as *const u32);
                    if flags & 1 != 0 {
                        cpu_n = cpu_n.wrapping_add(1);
                    }
                }
            } else if etype == 1 && off + 12 <= end {
                // IOAPIC: id@2, reserved@3, address@4 (u32), gsi_base@8 (u32)
                let addr =
                    core::ptr::read_unaligned((table as *const u8).add(off + 4) as *const u32);
                if ioapic_phys.is_none() {
                    ioapic_phys = Some(addr);
                }
            }
            off = off.wrapping_add(elen);
        }
        return Some(MadtInfo {
            lapic_phys: lapic,
            cpu_n,
            ioapic_phys,
        });
    }
    None
}

/// Back-compat helper.
pub unsafe fn find_madt_lapic(
    rsdp_phys: u64,
    pml4: u64,
    hhdm: u64,
    frames: &mut FrameBump,
) -> Option<u32> {
    find_madt(rsdp_phys, pml4, hhdm, frames).map(|m| m.lapic_phys)
}
