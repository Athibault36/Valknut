//! CPUID brand string smoke.

#[inline]
unsafe fn cpuid(leaf: u32) -> (u32, u32, u32, u32) {
    let eax: u32;
    let ebx: u32;
    let ecx: u32;
    let edx: u32;
    core::arch::asm!(
        "push rbx",
        "cpuid",
        "mov {ebx_out:e}, ebx",
        "pop rbx",
        inout("eax") leaf => eax,
        ebx_out = out(reg) ebx,
        inout("ecx") 0u32 => ecx,
        out("edx") edx,
        options(nostack, preserves_flags),
    );
    (eax, ebx, ecx, edx)
}

fn store_regs(out: &mut [u8], off: usize, a: u32, b: u32, c: u32, d: u32) {
    for (i, w) in [a, b, c, d].into_iter().enumerate() {
        let base = off + i * 4;
        out[base..base + 4].copy_from_slice(&w.to_le_bytes());
    }
}

/// Fill `out` with the CPU brand string (trimmed). Returns byte length.
pub fn brand_string(out: &mut [u8; 48]) -> usize {
    out.fill(0);
    unsafe {
        let (max_ext, _, _, _) = cpuid(0x8000_0000);
        if max_ext < 0x8000_0004 {
            return 0;
        }
        let (a, b, c, d) = cpuid(0x8000_0002);
        store_regs(out, 0, a, b, c, d);
        let (a, b, c, d) = cpuid(0x8000_0003);
        store_regs(out, 16, a, b, c, d);
        let (a, b, c, d) = cpuid(0x8000_0004);
        store_regs(out, 32, a, b, c, d);
    }
    let mut end = 48;
    while end > 0 && (out[end - 1] == 0 || out[end - 1] == b' ') {
        end -= 1;
    }
    let mut start = 0;
    while start < end && out[start] == b' ' {
        start += 1;
    }
    if start > 0 {
        out.copy_within(start..end, 0);
        end -= start;
        out[end..].fill(0);
    }
    end
}

/// CPUID.1 display family/model (Intel/AMD encoding).
pub fn family_model() -> (u32, u32) {
    unsafe {
        let (eax, _, _, _) = cpuid(1);
        let mut family = (eax >> 8) & 0xf;
        let mut model = (eax >> 4) & 0xf;
        let ext_model = (eax >> 16) & 0xf;
        let ext_family = (eax >> 20) & 0xff;
        if family == 0xf {
            family = family.wrapping_add(ext_family);
        }
        if family == 0x6 || family == 0xf {
            model = model.wrapping_add(ext_model << 4);
        }
        (family, model)
    }
}

/// Read CR4.
pub fn read_cr4() -> u64 {
    let v: u64;
    unsafe {
        core::arch::asm!("mov {}, cr4", out(reg) v, options(nostack, nomem, preserves_flags));
    }
    v
}

/// Read CR0.
pub fn read_cr0() -> u64 {
    let v: u64;
    unsafe {
        core::arch::asm!("mov {}, cr0", out(reg) v, options(nostack, nomem, preserves_flags));
    }
    v
}

/// True if PE and PG are set (long-mode paging path).
pub fn cr0_smoke_ok() -> bool {
    let c = read_cr0();
    (c & 1) != 0 && (c & (1 << 31)) != 0
}

/// True if PAE (bit5) and OSFXSR (bit9) are set (long-mode + SSE path).
pub fn cr4_smoke_ok() -> bool {
    let c = read_cr4();
    (c & (1 << 5)) != 0 && (c & (1 << 9)) != 0
}

/// SGDT in long mode: 2-byte limit + 8-byte base.
#[repr(C, packed)]
struct Gdtr {
    limit: u16,
    base: u64,
}

/// Returns (base, limit) from SGDT.
pub fn sgdt() -> (u64, u16) {
    let mut d = Gdtr { limit: 0, base: 0 };
    unsafe {
        core::arch::asm!(
            "sgdt [{}]",
            in(reg) &mut d,
            options(nostack, preserves_flags),
        );
    }
    (d.base, d.limit)
}

/// SIDT in long mode: 2-byte limit + 8-byte base.
pub fn sidt() -> (u64, u16) {
    let mut d = Gdtr { limit: 0, base: 0 };
    unsafe {
        core::arch::asm!(
            "sidt [{}]",
            in(reg) &mut d,
            options(nostack, preserves_flags),
        );
    }
    (d.base, d.limit)
}

/// Read RFLAGS via PUSHFQ.
pub fn read_rflags() -> u64 {
    let r: u64;
    unsafe {
        core::arch::asm!(
            "pushfq",
            "pop {}",
            out(reg) r,
            options(preserves_flags),
        );
    }
    r
}

/// Task register selector via STR (0 if unset).
pub fn read_tr() -> u16 {
    let tr: u16;
    unsafe {
        core::arch::asm!(
            "str {0:x}",
            out(reg) tr,
            options(nostack, nomem, preserves_flags),
        );
    }
    tr
}

/// CPUID leaf 0 → max basic leaf.
pub fn max_basic_leaf() -> u32 {
    unsafe {
        let (eax, _, _, _) = cpuid(0);
        eax
    }
}

/// Detect hypervisor via CPUID.1:ECX[31] and leaf 0x40000000 signature.
/// Returns Some(12-byte ASCII signature) or None.
pub fn hypervisor_signature(out: &mut [u8; 12]) -> bool {
    out.fill(0);
    unsafe {
        let (_a, _b, c, _d) = cpuid(1);
        if (c & (1 << 31)) == 0 {
            return false;
        }
        let (max_hv, _, _, _) = cpuid(0x4000_0000);
        if max_hv < 0x4000_0000 {
            return false;
        }
        let (_eax, ebx, ecx, edx) = cpuid(0x4000_0000);
        out[0..4].copy_from_slice(&ebx.to_le_bytes());
        out[4..8].copy_from_slice(&ecx.to_le_bytes());
        out[8..12].copy_from_slice(&edx.to_le_bytes());
        true
    }
}

/// CPUID.1 feature bits of interest: (sse2, apic, hypervisor).
pub fn feature_bits() -> (bool, bool, bool) {
    unsafe {
        let (_a, _b, c, d) = cpuid(1);
        let sse2 = (d & (1 << 26)) != 0;
        let apic = (d & (1 << 9)) != 0;
        let hv = (c & (1 << 31)) != 0;
        (sse2, apic, hv)
    }
}

/// Decode 64-bit TSS base from GDT at TR selector (system segment, 16 bytes).
pub unsafe fn tss_base_from_gdt() -> Option<u64> {
    let tr = read_tr();
    if tr == 0 || (tr & 0x7) != 0 {
        return None;
    }
    let (gdt_base, gdt_limit) = sgdt();
    let off = (tr & !0x7) as u64;
    if off.wrapping_add(15) > gdt_limit as u64 {
        return None;
    }
    let desc = (gdt_base + off) as *const u8;
    let b0 = core::ptr::read_unaligned(desc.add(2) as *const u16) as u64;
    let b1 = *desc.add(4) as u64;
    let b2 = *desc.add(7) as u64;
    let b3 = core::ptr::read_unaligned(desc.add(8) as *const u32) as u64;
    Some(b0 | (b1 << 16) | (b2 << 24) | (b3 << 32))
}
