//! SMBIOS 2.x entry point + type-1 manufacturer smoke.

use crate::paging::{self, MapError, KERNEL_RW, PCD, PWT};
use crate::phys::FrameBump;

const WIN_BASE: u64 = 0xFFFF_FE00_0020_0000;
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
    match paging::map_4k(pml4, hhdm, frames, win, page, KERNEL_RW | PCD | PWT) {
        Ok(()) | Err(MapError::AlreadyMapped) => Ok(win.wrapping_add(off)),
        Err(e) => Err(e),
    }
}

fn string_at(strings: &[u8], index: u8, out: &mut [u8]) -> Option<usize> {
    if index == 0 {
        return None;
    }
    let mut cur = 1u8;
    let mut i = 0usize;
    while i < strings.len() {
        if cur == index {
            let start = i;
            while i < strings.len() && strings[i] != 0 {
                i += 1;
            }
            let n = (i - start).min(out.len());
            out[..n].copy_from_slice(&strings[start..start + n]);
            return Some(n);
        }
        while i < strings.len() && strings[i] != 0 {
            i += 1;
        }
        if i >= strings.len() {
            break;
        }
        i += 1; // skip NUL
        if i < strings.len() && strings[i] == 0 {
            break; // end of string set
        }
        cur = cur.wrapping_add(1);
    }
    None
}

/// Parse SMBIOS 2.x entry at `entry_phys`; fill `out` with type-1 manufacturer.
/// Returns byte length on success.
pub unsafe fn type1_manufacturer(
    entry_phys: u64,
    pml4: u64,
    hhdm: u64,
    frames: &mut FrameBump,
    out: &mut [u8; 64],
) -> Option<usize> {
    out.fill(0);
    let ep = map_uc(pml4, hhdm, frames, entry_phys, 0).ok()?;
    let sig = core::slice::from_raw_parts(ep as *const u8, 4);
    if sig != b"_SM_" {
        return None;
    }
    // structure_table_length @0x16 (u16), structure_table_address @0x18 (u32)
    let table_len =
        core::ptr::read_unaligned((ep as *const u8).add(0x16) as *const u16) as usize;
    let table_phys =
        core::ptr::read_unaligned((ep as *const u8).add(0x18) as *const u32) as u64;
    if table_len == 0 || table_len > 0x10000 {
        return None;
    }

    // Map first page of the structure table (enough for QEMU's small tables).
    let table = map_uc(pml4, hhdm, frames, table_phys, 1).ok()?;
    let avail = (4096 - (table_phys as usize & 0xfff)).min(table_len);
    let bytes = core::slice::from_raw_parts(table as *const u8, avail);

    let mut off = 0usize;
    while off + 4 <= bytes.len() {
        let typ = bytes[off];
        let len = bytes[off + 1] as usize;
        if len < 4 || off + len > bytes.len() {
            break;
        }
        // Strings follow formatted area; terminated by double NUL.
        let mut s = off + len;
        while s + 1 < bytes.len() {
            if bytes[s] == 0 && bytes[s + 1] == 0 {
                s += 2;
                break;
            }
            s += 1;
        }
        if typ == 1 && len >= 5 {
            let idx = bytes[off + 4];
            let strings = &bytes[off + len..s.saturating_sub(2).max(off + len)];
            if let Some(n) = string_at(strings, idx, out) {
                return Some(n);
            }
        }
        off = s;
        if off >= avail {
            break;
        }
    }
    None
}
