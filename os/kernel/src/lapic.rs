//! Local APIC (MMIO at 0xFEE0_0000) — enable + EOI for IOAPIC IRQs.

const LAPIC_PHYS: u64 = 0xFEE0_0000;
const LAPIC_EOI: u32 = 0xB0;
const LAPIC_SVR: u32 = 0xF0;
const LAPIC_SVR_ENABLE: u32 = 1 << 8;

static mut LAPIC_VIRT: u64 = 0;

#[inline]
unsafe fn reg(offset: u32) -> *mut u32 {
    (LAPIC_VIRT + offset as u64) as *mut u32
}

/// Map LAPIC via HHDM and enable the software APIC enable bit in SVR.
pub unsafe fn init(hhdm: u64) {
    LAPIC_VIRT = LAPIC_PHYS + hhdm;
    let svr = reg(LAPIC_SVR);
    let mut v = core::ptr::read_volatile(svr);
    v |= LAPIC_SVR_ENABLE;
    // Spurious vector 0xFF (must have bit 8 set for enable; low 8 = vector).
    v = (v & !0xFF) | 0xFF | LAPIC_SVR_ENABLE;
    core::ptr::write_volatile(svr, v);
}

pub unsafe fn eoi() {
    if LAPIC_VIRT != 0 {
        core::ptr::write_volatile(reg(LAPIC_EOI), 0);
    }
}

pub fn ready() -> bool {
    unsafe { LAPIC_VIRT != 0 }
}
