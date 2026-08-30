//! Early PCI config-space probe (virtio discovery smoke).

use core::sync::atomic::{AtomicU64, Ordering};

const CONFIG_ADDR: u16 = 0xCF8;
const CONFIG_DATA: u16 = 0xCFC;

static LAST_SCAN: AtomicU64 = AtomicU64::new(0);

/// Red Hat / QEMU virtio vendor.
pub const VENDOR_VIRTIO: u16 = 0x1AF4;
pub const DEVICE_VIRTIO_NET: u16 = 0x1000;
pub const DEVICE_VIRTIO_BLK: u16 = 0x1001;
pub const DEVICE_VIRTIO_NET_MODERN: u16 = 0x1041;
pub const DEVICE_VIRTIO_BLK_MODERN: u16 = 0x1042;

#[inline]
unsafe fn outl(port: u16, val: u32) {
    core::arch::asm!("out dx, eax", in("dx") port, in("eax") val, options(nostack, preserves_flags));
}

#[inline]
unsafe fn inl(port: u16) -> u32 {
    let val: u32;
    core::arch::asm!("in eax, dx", in("dx") port, out("eax") val, options(nostack, preserves_flags));
    val
}

fn config_addr(bus: u8, device: u8, function: u8, offset: u8) -> u32 {
    0x8000_0000
        | ((bus as u32) << 16)
        | ((device as u32) << 11)
        | ((function as u32) << 8)
        | ((offset as u32) & 0xFC)
}

pub unsafe fn read_u32(bus: u8, device: u8, function: u8, offset: u8) -> u32 {
    outl(CONFIG_ADDR, config_addr(bus, device, function, offset));
    inl(CONFIG_DATA)
}

pub unsafe fn read_vendor_device(bus: u8, device: u8, function: u8) -> Option<(u16, u16)> {
    let id = read_u32(bus, device, function, 0);
    let vendor = (id & 0xFFFF) as u16;
    if vendor == 0xFFFF {
        return None;
    }
    let dev = ((id >> 16) & 0xFFFF) as u16;
    Some((vendor, dev))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VirtioKind {
    Net,
    Blk,
    Other,
}

pub fn classify_virtio(device: u16) -> VirtioKind {
    match device {
        DEVICE_VIRTIO_NET | DEVICE_VIRTIO_NET_MODERN => VirtioKind::Net,
        DEVICE_VIRTIO_BLK | DEVICE_VIRTIO_BLK_MODERN => VirtioKind::Blk,
        _ => VirtioKind::Other,
    }
}

pub unsafe fn read_bar0(bus: u8, device: u8, function: u8) -> (u32, bool) {
    let raw = read_u32(bus, device, function, 0x10);
    let is_io = (raw & 1) != 0;
    let addr = if is_io { raw & !0x3 } else { raw & !0xF };
    (addr, is_io)
}

/// Decode BAR at config offset `bar_off` (0x10, 0x14, …). Returns (addr, is_io, raw).
pub unsafe fn read_bar(bus: u8, device: u8, function: u8, bar_off: u8) -> (u32, bool, u32) {
    let raw = read_u32(bus, device, function, bar_off);
    if raw == 0 || raw == 0xFFFF_FFFF {
        return (0, false, raw);
    }
    let is_io = (raw & 1) != 0;
    let addr = if is_io { raw & !0x3 } else { raw & !0xF };
    (addr, is_io, raw)
}

/// First virtio device of `kind` on bus 0, if any: (bus, dev, func, bar0, is_io).
pub unsafe fn find_virtio(kind: VirtioKind) -> Option<(u8, u8, u8, u32, bool)> {
    for device in 0..32u8 {
        for function in 0..8u8 {
            let Some((vendor, dev)) = read_vendor_device(0, device, function) else {
                if function == 0 {
                    break;
                }
                continue;
            };
            if vendor != VENDOR_VIRTIO {
                continue;
            }
            if classify_virtio(dev) == kind {
                let (bar0, is_io) = read_bar0(0, device, function);
                return Some((0, device, function, bar0, is_io));
            }
        }
    }
    None
}

#[inline]
unsafe fn outw(port: u16, val: u16) {
    core::arch::asm!("out dx, ax", in("dx") port, in("ax") val, options(nostack, preserves_flags));
}

#[inline]
unsafe fn inw(port: u16) -> u16 {
    let val: u16;
    core::arch::asm!("in ax, dx", in("dx") port, out("ax") val, options(nostack, preserves_flags));
    val
}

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

pub unsafe fn write_u32(bus: u8, device: u8, function: u8, offset: u8, value: u32) {
    outl(CONFIG_ADDR, config_addr(bus, device, function, offset));
    outl(CONFIG_DATA, value);
}

pub unsafe fn write_u16(bus: u8, device: u8, function: u8, offset: u8, value: u16) {
    let aligned = offset & !3;
    let shift = (offset & 3) * 8;
    let mut dword = read_u32(bus, device, function, aligned);
    dword &= !(0xFFFFu32 << shift);
    dword |= (value as u32) << shift;
    write_u32(bus, device, function, aligned, dword);
}

/// Enable I/O space + bus master on the device; clear Interrupt Disable.
pub unsafe fn enable_bus_master(bus: u8, device: u8, function: u8) {
    let cmd = (read_u32(bus, device, function, 0x04) & 0xFFFF) as u16;
    write_u16(bus, device, function, 0x04, (cmd | 0x5) & !0x400);
}

/// PCI interrupt line (config 0x3C).
pub unsafe fn interrupt_line(bus: u8, device: u8, function: u8) -> u8 {
    (read_u32(bus, device, function, 0x3C) & 0xFF) as u8
}

/// Legacy virtio IO helpers (BAR is an I/O port base).
pub mod legacy_io {
    use super::{inb, inl, inw, outb, outl, outw};

    pub const HOST_FEATURES: u16 = 0;
    pub const GUEST_FEATURES: u16 = 4;
    pub const QUEUE_PFN: u16 = 8;
    pub const QUEUE_NUM: u16 = 12;
    pub const QUEUE_SEL: u16 = 14;
    pub const QUEUE_NOTIFY: u16 = 16;
    pub const STATUS: u16 = 18;
    pub const ISR: u16 = 19;

    pub unsafe fn read_features(iobase: u16) -> u32 {
        inl(iobase + HOST_FEATURES)
    }
    pub unsafe fn write_guest_features(iobase: u16, feats: u32) {
        outl(iobase + GUEST_FEATURES, feats);
    }
    pub unsafe fn write_status(iobase: u16, status: u8) {
        outb(iobase + STATUS, status);
    }
    pub unsafe fn read_status(iobase: u16) -> u8 {
        inb(iobase + STATUS)
    }
    pub unsafe fn select_queue(iobase: u16, index: u16) {
        outw(iobase + QUEUE_SEL, index);
    }
    pub unsafe fn queue_num(iobase: u16) -> u16 {
        inw(iobase + QUEUE_NUM)
    }
    pub unsafe fn write_queue_num(iobase: u16, num: u16) {
        outw(iobase + QUEUE_NUM, num);
    }
    pub unsafe fn write_queue_pfn(iobase: u16, pfn: u32) {
        outl(iobase + QUEUE_PFN, pfn);
    }
    pub unsafe fn notify(iobase: u16, index: u16) {
        outw(iobase + QUEUE_NOTIFY, index);
    }
    pub unsafe fn read_isr(iobase: u16) -> u8 {
        inb(iobase + ISR)
    }
    /// Legacy device-specific config starts at offset 20.
    pub unsafe fn read_config_u8(iobase: u16, offset: u16) -> u8 {
        inb(iobase + 20 + offset)
    }

    /// Legacy device config dword (virtio-blk capacity lo/hi at offset 0/4).
    pub unsafe fn read_config_u32(iobase: u16, offset: u16) -> u32 {
        inl(iobase + 20 + offset)
    }

    pub unsafe fn read_blk_capacity_sectors(iobase: u16) -> u64 {
        let lo = read_config_u32(iobase, 0) as u64;
        let hi = read_config_u32(iobase, 4) as u64;
        lo | (hi << 32)
    }
}

/// Scan bus 0 for virtio devices; returns counts (net, blk, other_virtio, total_funcs).
pub unsafe fn scan_bus0_virtio() -> (u32, u32, u32, u32) {
    let mut net = 0u32;
    let mut blk = 0u32;
    let mut other = 0u32;
    let mut total = 0u32;
    for device in 0..32u8 {
        for function in 0..8u8 {
            let Some((vendor, dev)) = read_vendor_device(0, device, function) else {
                if function == 0 {
                    break;
                }
                continue;
            };
            total += 1;
            if vendor != VENDOR_VIRTIO {
                continue;
            }
            match classify_virtio(dev) {
                VirtioKind::Net => net += 1,
                VirtioKind::Blk => blk += 1,
                VirtioKind::Other => other += 1,
            }
        }
    }
    LAST_SCAN.store(
        ((total as u64) << 48)
            | ((other as u64) << 32)
            | ((blk as u64) << 16)
            | (net as u64),
        Ordering::Relaxed,
    );
    (net, blk, other, total)
}

/// Last `scan_bus0_virtio` counts: (net, blk, other, total).
pub fn last_scan_counts() -> (u32, u32, u32, u32) {
    let v = LAST_SCAN.load(Ordering::Relaxed);
    (
        (v & 0xffff) as u32,
        ((v >> 16) & 0xffff) as u32,
        ((v >> 32) & 0xffff) as u32,
        ((v >> 48) & 0xffff) as u32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify() {
        assert_eq!(classify_virtio(DEVICE_VIRTIO_NET), VirtioKind::Net);
        assert_eq!(classify_virtio(DEVICE_VIRTIO_BLK_MODERN), VirtioKind::Blk);
        assert_eq!(classify_virtio(0x1050), VirtioKind::Other);
    }
}
