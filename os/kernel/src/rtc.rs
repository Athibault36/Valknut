//! CMOS RTC (MC146818) via ports 0x70/0x71.

const CMOS_ADDR: u16 = 0x70;
const CMOS_DATA: u16 = 0x71;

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

unsafe fn cmos_read(reg: u8) -> u8 {
    // NMI disable bit kept clear (bit 7 = 0).
    outb(CMOS_ADDR, reg & 0x7F);
    inb(CMOS_DATA)
}

fn bcd_to_bin(v: u8) -> u8 {
    ((v >> 4) * 10) + (v & 0x0F)
}

/// Read wall-clock fields; returns (hour, min, sec) in binary.
pub unsafe fn read_hms() -> (u8, u8, u8) {
    // Wait briefly while Update-In-Progress (reg 0x0A bit 7) is set.
    for _ in 0..100_000 {
        if cmos_read(0x0A) & 0x80 == 0 {
            break;
        }
        core::hint::spin_loop();
    }
    let mut sec = cmos_read(0x00);
    let mut min = cmos_read(0x02);
    let mut hour = cmos_read(0x04);
    let status_b = cmos_read(0x0B);
    if status_b & 0x04 == 0 {
        // BCD mode
        sec = bcd_to_bin(sec);
        min = bcd_to_bin(min);
        hour = bcd_to_bin(hour & 0x7F);
    }
    (hour, min, sec)
}
