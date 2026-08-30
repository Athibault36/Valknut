//! SSE / x87 enable + FXSAVE smoke.

/// Enable SSE (and FXSAVE/FXRSTOR) via CR0/CR4.
///
/// CR0: clear EM (bit 2), set MP (bit 1), set NE (bit 5).
/// CR4: set OSFXSR (bit 9), OSXMMEXCPT (bit 10).
pub unsafe fn enable_sse() {
    let mut cr0: u64;
    core::arch::asm!("mov {}, cr0", out(reg) cr0, options(nostack, nomem, preserves_flags));
    cr0 &= !(1 << 2); // EM = 0
    cr0 |= 1 << 1; // MP = 1
    cr0 |= 1 << 5; // NE = 1
    core::arch::asm!("mov cr0, {}", in(reg) cr0, options(nostack, nomem, preserves_flags));

    let mut cr4: u64;
    core::arch::asm!("mov {}, cr4", out(reg) cr4, options(nostack, nomem, preserves_flags));
    cr4 |= 1 << 9; // OSFXSR
    cr4 |= 1 << 10; // OSXMMEXCPT
    core::arch::asm!("mov cr4, {}", in(reg) cr4, options(nostack, nomem, preserves_flags));
}

/// Run FXSAVE into an aligned buffer; returns true if it completed without faulting
/// (caller must have enabled SSE first). Writes a non-zero probe into XMM0 first.
pub unsafe fn fxsave_smoke() -> bool {
    enable_sse();

    // XMM0 = 0x564B4E55_00000001 ("VKNU" + tag) via movd.
    let probe: u32 = 0x564B_4E55;
    core::arch::asm!(
        "movd xmm0, {probe:e}",
        probe = in(reg) probe,
        options(nostack, nomem, preserves_flags),
    );

    #[repr(C, align(16))]
    struct FxBuf([u8; 512]);
    let mut buf = FxBuf([0u8; 512]);
    let ptr = buf.0.as_mut_ptr();
    core::arch::asm!(
        "fxsave [{}]",
        in(reg) ptr,
        options(nostack, preserves_flags),
    );

    // FXSAVE layout: XMM0 starts at offset 160.
    let xmm0_lo = u32::from_le_bytes([buf.0[160], buf.0[161], buf.0[162], buf.0[163]]);
    xmm0_lo == probe
}
