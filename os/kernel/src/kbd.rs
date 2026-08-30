//! PS/2 i8042 poll (Lightning: one scancode / probe smoke).

const DATA: u16 = 0x60;
const STATUS: u16 = 0x64;

const STATUS_OBF: u8 = 1; // output buffer full (data ready)
const STATUS_IBF: u8 = 2; // input buffer full (don't write)

#[inline]
unsafe fn outb(port: u16, val: u8) {
    core::arch::asm!("out dx, al", in("dx") port, in("al") val, options(nostack, preserves_flags));
}

#[inline]
unsafe fn inb(port: u16) -> u8 {
    let val: u8;
    core::arch::asm!("in al, dx", in("dx") port, out("al") val, options(nostack, preserves_flags));
    val
}

unsafe fn wait_ibf_clear(spins: u32) -> bool {
    for _ in 0..spins {
        if inb(STATUS) & STATUS_IBF == 0 {
            return true;
        }
        core::hint::spin_loop();
    }
    false
}

/// Enable keyboard interface and return controller status (+ optional scancode).
pub unsafe fn probe() -> (u8, Option<u8>) {
    // Enable keyboard (0xAE); ignore failure on exotic hosts.
    if wait_ibf_clear(100_000) {
        outb(STATUS, 0xAE);
    }
    let status = inb(STATUS);
    // Drain one byte if present (leftover BAT / key).
    let sc = if status & STATUS_OBF != 0 {
        Some(inb(DATA))
    } else {
        // Brief poll for a key (QEMU may have none under -display none).
        let mut got = None;
        for _ in 0..200_000 {
            let s = inb(STATUS);
            if s & STATUS_OBF != 0 {
                got = Some(inb(DATA));
                break;
            }
            core::hint::spin_loop();
        }
        got
    };
    (status, sc)
}
