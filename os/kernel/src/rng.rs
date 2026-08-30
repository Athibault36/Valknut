//! CPUID + RDRAND smoke.

#[inline]
unsafe fn cpuid(leaf: u32, sub: u32) -> (u32, u32, u32, u32) {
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
        inout("ecx") sub => ecx,
        out("edx") edx,
        options(nostack, preserves_flags),
    );
    (eax, ebx, ecx, edx)
}

/// True if CPUID.01H:ECX.RDRAND[bit 30] is set.
pub fn rdrand_supported() -> bool {
    unsafe {
        let (_a, _b, c, _d) = cpuid(1, 0);
        (c & (1 << 30)) != 0
    }
}

/// Try RDRAND; returns Some(value) on success.
pub fn rdrand64() -> Option<u64> {
    if !rdrand_supported() {
        return None;
    }
    unsafe {
        let mut val: u64;
        let mut ok: u8;
        // CF=1 on success.
        core::arch::asm!(
            "rdrand {val}",
            "setc {ok}",
            val = out(reg) val,
            ok = out(reg_byte) ok,
            options(nomem, nostack, preserves_flags),
        );
        if ok != 0 {
            Some(val)
        } else {
            None
        }
    }
}
