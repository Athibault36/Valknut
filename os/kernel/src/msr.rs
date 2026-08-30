//! MSR helpers (IA32_APIC_BASE smoke).

use core::sync::atomic::{AtomicU64, Ordering};

static APIC_MSR_BASE: AtomicU64 = AtomicU64::new(0);

pub fn set_apic_msr_base(base: u64) {
    APIC_MSR_BASE.store(base, Ordering::Relaxed);
}

pub fn apic_msr_base() -> u64 {
    APIC_MSR_BASE.load(Ordering::Relaxed)
}

/// Read MSR `index` → (edx:eax) as u64.
#[inline]
pub unsafe fn rdmsr(index: u32) -> u64 {
    let lo: u32;
    let hi: u32;
    core::arch::asm!(
        "rdmsr",
        in("ecx") index,
        out("eax") lo,
        out("edx") hi,
        options(nostack, nomem, preserves_flags),
    );
    ((hi as u64) << 32) | (lo as u64)
}

/// IA32_APIC_BASE (0x1B): bit11 = APIC global enable; bits 12+ = base.
pub const IA32_APIC_BASE: u32 = 0x1B;
/// IA32_EFER: LME bit8, LMA bit10 (Intel SDM).
pub const IA32_EFER: u32 = 0xC000_0080;

pub unsafe fn apic_base_msr() -> u64 {
    rdmsr(IA32_APIC_BASE)
}

pub unsafe fn efer() -> u64 {
    rdmsr(IA32_EFER)
}
