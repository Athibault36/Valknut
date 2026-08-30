//! Early paging: own CR3 + 4KiB map with freshly allocated table levels.

use crate::phys::FrameBump;

/// x86_64 4-level page table (512 entries).
#[repr(C, align(4096))]
pub struct PageTable {
    pub entries: [u64; 512],
}

impl PageTable {
    pub const fn empty() -> Self {
        Self { entries: [0; 512] }
    }
}

pub const PRESENT: u64 = 1;
pub const WRITABLE: u64 = 1 << 1;
pub const USER: u64 = 1 << 2;
pub const PWT: u64 = 1 << 3;
pub const PCD: u64 = 1 << 4;
/// Default kernel map flags (present + writable). NX left clear for early smoke.
pub const KERNEL_RW: u64 = PRESENT | WRITABLE;

/// Virtual address used for the Month 2 “own map” smoke (unused higher-half hole).
pub const SMOKE_VIRT: u64 = 0xFFFF_FE00_0000_0000;

pub fn read_cr3() -> u64 {
    let value: u64;
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) value, options(nomem, nostack, preserves_flags));
    }
    value
}

/// Load CR3. Caller must ensure `phys` is a valid PML4 physical address.
pub unsafe fn write_cr3(phys: u64) {
    core::arch::asm!("mov cr3, {}", in(reg) phys, options(nostack, preserves_flags));
}

pub fn phys_to_virt(phys: u64, hhdm_offset: u64) -> *mut u8 {
    (phys.wrapping_add(hhdm_offset)) as *mut u8
}

fn table_at(phys: u64, hhdm: u64) -> *mut PageTable {
    phys_to_virt(phys, hhdm) as *mut PageTable
}

fn pml4_index(virt: u64) -> usize {
    ((virt >> 39) & 0x1ff) as usize
}
fn pdpt_index(virt: u64) -> usize {
    ((virt >> 30) & 0x1ff) as usize
}
fn pd_index(virt: u64) -> usize {
    ((virt >> 21) & 0x1ff) as usize
}
fn pt_index(virt: u64) -> usize {
    ((virt >> 12) & 0x1ff) as usize
}

unsafe fn zero_table(phys: u64, hhdm: u64) {
    let ptr = table_at(phys, hhdm);
    core::ptr::write_bytes(ptr.cast::<u8>(), 0, core::mem::size_of::<PageTable>());
}

/// Ensure `entries[index]` points at a present table; allocate via `frames` if empty.
unsafe fn walk_or_alloc(
    entries: *mut [u64; 512],
    index: usize,
    frames: &mut FrameBump,
    hhdm: u64,
) -> Result<u64, MapError> {
    let ent = (*entries)[index];
    if ent & PRESENT != 0 {
        return Ok(ent & !0xfff);
    }
    let frame = frames.alloc_frame().ok_or(MapError::OutOfFrames)?;
    zero_table(frame, hhdm);
    (*entries)[index] = frame | PRESENT | WRITABLE;
    Ok(frame)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapError {
    OutOfFrames,
    AlreadyMapped,
    Misaligned,
}

/// Clone Limine's PML4 into `new_pml4_phys` and load it as CR3.
///
/// Lower-level tables remain shared with Limine until paths are rebuilt. Returns new CR3.
pub unsafe fn adopt_limine_pml4(new_pml4_phys: u64, hhdm_offset: u64) -> u64 {
    let old_cr3 = read_cr3();
    let old_phys = old_cr3 & !0xfff;
    let old = table_at(old_phys, hhdm_offset);
    let new = table_at(new_pml4_phys, hhdm_offset);

    core::ptr::write_bytes(new.cast::<u8>(), 0, core::mem::size_of::<PageTable>());
    core::ptr::copy_nonoverlapping(old, new, 1);

    let new_cr3 = (old_cr3 & 0xfff) | (new_pml4_phys & !0xfff);
    write_cr3(new_cr3);
    new_cr3
}

/// Map a single 4KiB page at `virt` → `phys` using **newly allocated** table levels
/// when entries are empty. Does not overwrite an existing leaf mapping.
pub unsafe fn map_4k(
    pml4_phys: u64,
    hhdm: u64,
    frames: &mut FrameBump,
    virt: u64,
    phys: u64,
    flags: u64,
) -> Result<(), MapError> {
    if virt & 0xfff != 0 || phys & 0xfff != 0 {
        return Err(MapError::Misaligned);
    }

    let pml4 = table_at(pml4_phys, hhdm);
    let pdpt_phys = walk_or_alloc(core::ptr::addr_of_mut!((*pml4).entries), pml4_index(virt), frames, hhdm)?;
    let pdpt = table_at(pdpt_phys, hhdm);
    let pd_phys = walk_or_alloc(core::ptr::addr_of_mut!((*pdpt).entries), pdpt_index(virt), frames, hhdm)?;
    let pd = table_at(pd_phys, hhdm);
    let pt_phys = walk_or_alloc(core::ptr::addr_of_mut!((*pd).entries), pd_index(virt), frames, hhdm)?;
    let pt = table_at(pt_phys, hhdm);

    let idx = pt_index(virt);
    if (*pt).entries[idx] & PRESENT != 0 {
        return Err(MapError::AlreadyMapped);
    }
    (*pt).entries[idx] = (phys & !0xfff) | (flags | PRESENT);

    // Flush this page's TLB entry.
    core::arch::asm!("invlpg [{}]", in(reg) virt, options(nostack, preserves_flags));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_table_size() {
        assert_eq!(core::mem::size_of::<PageTable>(), 4096);
    }

    #[test]
    fn phys_virt_roundtrip_offset() {
        let offset = 0xffff_8000_0000_0000u64;
        let phys = 0x100000u64;
        let virt = phys_to_virt(phys, offset) as u64;
        assert_eq!(virt, phys.wrapping_add(offset));
    }

    #[test]
    fn smoke_virt_indices() {
        assert_eq!(pml4_index(SMOKE_VIRT), 0x1fc);
        assert_eq!(pt_index(SMOKE_VIRT), 0);
    }
}
