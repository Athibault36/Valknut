//! I/O APIC MMIO (QEMU q35 default 0xFEC0_0000; prefer MADT address when known).

use crate::lapic;

const IOAPIC_PHYS_DEFAULT: u64 = 0xFEC0_0000;
const IOREGSEL: u32 = 0x00;
const IOWIN: u32 = 0x10;

/// Vector for virtio INTx (Lightning: 0x50).
pub const VIRTIO_VECTOR: u8 = 0x50;

static mut IOAPIC_VIRT: u64 = 0;
static mut IOAPIC_PHYS: u64 = IOAPIC_PHYS_DEFAULT;

#[inline]
unsafe fn sel(reg: u32) {
    core::ptr::write_volatile((IOAPIC_VIRT + IOREGSEL as u64) as *mut u32, reg);
}

#[inline]
unsafe fn win_read() -> u32 {
    core::ptr::read_volatile((IOAPIC_VIRT + IOWIN as u64) as *const u32)
}

#[inline]
unsafe fn win_write(val: u32) {
    core::ptr::write_volatile((IOAPIC_VIRT + IOWIN as u64) as *mut u32, val);
}

unsafe fn read(reg: u32) -> u32 {
    sel(reg);
    win_read()
}

unsafe fn write(reg: u32, val: u32) {
    sel(reg);
    win_write(val);
}

/// Init IOAPIC MMIO via HHDM at the default q35 address. Call after LAPIC init.
pub unsafe fn init(hhdm: u64) {
    bind(hhdm, IOAPIC_PHYS_DEFAULT);
}

/// Rebind IOAPIC to a physical base (from MADT type-1 entry, or same as default).
pub unsafe fn bind(hhdm: u64, phys: u64) {
    IOAPIC_PHYS = phys;
    IOAPIC_VIRT = phys.wrapping_add(hhdm);
    let _ = read(0); // ID register smoke
}

pub fn phys_base() -> u64 {
    unsafe { IOAPIC_PHYS }
}

/// Route GSI `gsi` → [`VIRTIO_VECTOR`], fixed delivery to BSP, edge, active-high, unmasked.
pub unsafe fn route_gsi(gsi: u8) {
    if IOAPIC_VIRT == 0 || !lapic::ready() {
        return;
    }
    // Redirection entry: low at 0x10+2*i, high at 0x11+2*i
    let i = gsi as u32;
    let low_reg = 0x10 + 2 * i;
    let high_reg = 0x11 + 2 * i;
    // High: destination APIC ID 0 in bits 56–63 of the 64-bit entry → bits 24–31 of high dword.
    write(high_reg, 0);
    // Low: vector | delivery fixed(0) | dest phys(0) | edge(0) | active high(0) | unmasked(0)
    write(low_reg, VIRTIO_VECTOR as u32);
}

pub fn ready() -> bool {
    unsafe { IOAPIC_VIRT != 0 }
}
