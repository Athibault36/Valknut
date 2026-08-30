//! Legacy virtio-blk: sector read/write (Lightning design goal).

use core::sync::atomic::{AtomicU64, Ordering};

use crate::pci::{self, legacy_io};
use crate::phys::FrameBump;

static BLK_SECTORS: AtomicU64 = AtomicU64::new(0);

/// Record virtio-blk capacity for shell `cap`.
pub fn set_blk_sectors(n: u64) {
    BLK_SECTORS.store(n, Ordering::Relaxed);
}

pub fn blk_sectors() -> u64 {
    BLK_SECTORS.load(Ordering::Relaxed)
}

const ACKNOWLEDGE: u8 = 1;
const DRIVER: u8 = 2;
const DRIVER_OK: u8 = 4;
const FAILED: u8 = 128;

const VRING_DESC_F_NEXT: u16 = 1;
const VRING_DESC_F_WRITE: u16 = 2;

const VIRTIO_BLK_T_IN: u32 = 0;
const VIRTIO_BLK_T_OUT: u32 = 1;
const VIRTIO_BLK_T_FLUSH: u32 = 4;
const VIRTIO_BLK_S_OK: u8 = 0;
/// Host features bit 9 = FLUSH.
const VIRTIO_BLK_F_FLUSH: u32 = 1 << 9;

#[repr(C)]
struct BlkReqHdr {
    type_: u32,
    ioprio: u32,
    sector: u64,
}

#[repr(C)]
struct VRingDesc {
    addr: u64,
    len: u32,
    flags: u16,
    next: u16,
}

#[repr(C)]
struct VRingAvail {
    flags: u16,
    idx: u16,
}

#[repr(C)]
struct VRingUsed {
    flags: u16,
    idx: u16,
}

fn align_up(v: usize, a: usize) -> usize {
    (v + a - 1) & !(a - 1)
}

unsafe fn xfer(
    bus: u8,
    device: u8,
    function: u8,
    iobase: u16,
    frames: &mut FrameBump,
    hhdm: u64,
    lba: u64,
    buf: &mut [u8],
    write: bool,
) -> Result<bool, &'static str> {
    if buf.is_empty() || buf.len() % 512 != 0 || buf.len() > 4096 {
        return Err("bad len");
    }

    pci::enable_bus_master(bus, device, function);
    let irq = pci::interrupt_line(bus, device, function);
    crate::interrupt::enable_virtio_irq(irq);

    legacy_io::write_status(iobase, 0);
    legacy_io::write_status(iobase, ACKNOWLEDGE);
    legacy_io::write_status(iobase, ACKNOWLEDGE | DRIVER);

    let _host = legacy_io::read_features(iobase);
    legacy_io::write_guest_features(iobase, 0);

    legacy_io::select_queue(iobase, 0);
    let qsz = legacy_io::queue_num(iobase) as usize;
    if qsz == 0 || qsz > 256 {
        return Err("bad queue size");
    }
    legacy_io::write_queue_num(iobase, qsz as u16);

    let desc_bytes = 16 * qsz;
    let avail_bytes = 6 + 2 * qsz;
    let used_bytes = 6 + 8 * qsz;
    let used_off = align_up(desc_bytes + avail_bytes, 4096);
    let total = used_off + used_bytes;
    let pages = (total + 4095) / 4096;
    let queue_phys = frames
        .alloc_contiguous(pages)
        .ok_or("no queue frames")?;
    let queue = (queue_phys + hhdm) as *mut u8;
    core::ptr::write_bytes(queue, 0, pages * 4096);

    let extra_phys = frames.alloc_frame().ok_or("no extra frame")?;
    core::ptr::write_bytes((extra_phys + hhdm) as *mut u8, 0, 4096);

    let hdr_phys = extra_phys;
    let status_phys = extra_phys + 256;
    let data_phys = frames.alloc_frame().ok_or("no data frame")?;
    let data = (data_phys + hhdm) as *mut u8;
    if write {
        core::ptr::copy_nonoverlapping(buf.as_ptr(), data, buf.len());
    } else {
        core::ptr::write_bytes(data, 0, buf.len());
    }

    let hdr = (hdr_phys + hhdm) as *mut BlkReqHdr;
    (*hdr).type_ = if write {
        VIRTIO_BLK_T_OUT
    } else {
        VIRTIO_BLK_T_IN
    };
    (*hdr).ioprio = 0;
    (*hdr).sector = lba;
    *((status_phys + hhdm) as *mut u8) = 0xFF;

    // OUT: device reads data (no WRITE). IN: device writes data (WRITE).
    let data_flags = if write {
        VRING_DESC_F_NEXT
    } else {
        VRING_DESC_F_NEXT | VRING_DESC_F_WRITE
    };

    let descs = queue as *mut VRingDesc;
    (*descs.add(0)) = VRingDesc {
        addr: hdr_phys,
        len: core::mem::size_of::<BlkReqHdr>() as u32,
        flags: VRING_DESC_F_NEXT,
        next: 1,
    };
    (*descs.add(1)) = VRingDesc {
        addr: data_phys,
        len: buf.len() as u32,
        flags: data_flags,
        next: 2,
    };
    (*descs.add(2)) = VRingDesc {
        addr: status_phys,
        len: 1,
        flags: VRING_DESC_F_WRITE,
        next: 0,
    };

    let avail = queue.add(desc_bytes) as *mut VRingAvail;
    let avail_ring = (avail as *mut u8).add(4) as *mut u16;
    (*avail).flags = 0;
    *avail_ring = 0;
    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
    (*avail).idx = 1;

    let used = queue.add(used_off) as *mut VRingUsed;
    let used_idx_start = (*used).idx;

    legacy_io::write_queue_pfn(iobase, (queue_phys / 4096) as u32);
    legacy_io::write_status(iobase, ACKNOWLEDGE | DRIVER | DRIVER_OK);
    if legacy_io::read_status(iobase) & FAILED != 0 {
        return Err("device failed");
    }

    crate::interrupt::clear_virtio_irq();
    legacy_io::notify(iobase, 0);

    let mut spins = 0u32;
    let mut irq_hit = false;
    while (*used).idx == used_idx_start {
        if crate::interrupt::take_virtio_irq() {
            irq_hit = true;
            let _ = legacy_io::read_isr(iobase);
        }
        spins = spins.wrapping_add(1);
        if spins > 50_000_000 {
            return Err("timeout");
        }
        core::hint::spin_loop();
    }
    if crate::interrupt::take_virtio_irq() {
        irq_hit = true;
    }
    let _ = legacy_io::read_isr(iobase);

    let status = *((status_phys + hhdm) as *const u8);
    if status != VIRTIO_BLK_S_OK {
        return Err("blk status");
    }

    if !write {
        core::ptr::copy_nonoverlapping(data, buf.as_mut_ptr(), buf.len());
    }
    Ok(irq_hit)
}

/// Read `buf.len()` bytes from `lba` (len multiple of 512, ≤4096).
pub unsafe fn read_sectors_irq(
    bus: u8,
    device: u8,
    function: u8,
    iobase: u16,
    frames: &mut FrameBump,
    hhdm: u64,
    lba: u64,
    buf: &mut [u8],
) -> Result<bool, &'static str> {
    xfer(bus, device, function, iobase, frames, hhdm, lba, buf, false)
}

/// Write `buf` starting at `lba` (OUT request).
pub unsafe fn write_sectors_irq(
    bus: u8,
    device: u8,
    function: u8,
    iobase: u16,
    frames: &mut FrameBump,
    hhdm: u64,
    lba: u64,
    buf: &mut [u8],
) -> Result<bool, &'static str> {
    xfer(bus, device, function, iobase, frames, hhdm, lba, buf, true)
}

pub unsafe fn read_sectors(
    bus: u8,
    device: u8,
    function: u8,
    iobase: u16,
    frames: &mut FrameBump,
    hhdm: u64,
    lba: u64,
    buf: &mut [u8],
) -> Result<(), &'static str> {
    read_sectors_irq(bus, device, function, iobase, frames, hhdm, lba, buf).map(|_| ())
}

pub unsafe fn read_sector0(
    bus: u8,
    device: u8,
    function: u8,
    iobase: u16,
    frames: &mut FrameBump,
    hhdm: u64,
    sector_buf: &mut [u8; 512],
) -> Result<(), &'static str> {
    read_sectors(
        bus,
        device,
        function,
        iobase,
        frames,
        hhdm,
        0,
        sector_buf.as_mut_slice(),
    )
}

/// Issue FLUSH (type 4) if host advertises VIRTIO_BLK_F_FLUSH; else Ok(false)=skip.
pub unsafe fn flush_if_supported(
    bus: u8,
    device: u8,
    function: u8,
    iobase: u16,
    frames: &mut FrameBump,
    hhdm: u64,
) -> Result<bool, &'static str> {
    pci::enable_bus_master(bus, device, function);
    legacy_io::write_status(iobase, 0);
    legacy_io::write_status(iobase, ACKNOWLEDGE);
    legacy_io::write_status(iobase, ACKNOWLEDGE | DRIVER);
    let host = legacy_io::read_features(iobase);
    if host & VIRTIO_BLK_F_FLUSH == 0 {
        legacy_io::write_status(iobase, 0);
        return Ok(false);
    }
    legacy_io::write_guest_features(iobase, VIRTIO_BLK_F_FLUSH);

    let irq = pci::interrupt_line(bus, device, function);
    crate::interrupt::enable_virtio_irq(irq);

    legacy_io::select_queue(iobase, 0);
    let qsz = legacy_io::queue_num(iobase) as usize;
    if qsz == 0 || qsz > 256 {
        return Err("bad queue size");
    }
    legacy_io::write_queue_num(iobase, qsz as u16);

    let desc_bytes = 16 * qsz;
    let avail_bytes = 6 + 2 * qsz;
    let used_bytes = 6 + 8 * qsz;
    let used_off = align_up(desc_bytes + avail_bytes, 4096);
    let total = used_off + used_bytes;
    let pages = (total + 4095) / 4096;
    let queue_phys = frames.alloc_contiguous(pages).ok_or("no queue frames")?;
    let queue = (queue_phys + hhdm) as *mut u8;
    core::ptr::write_bytes(queue, 0, pages * 4096);

    let extra_phys = frames.alloc_frame().ok_or("no extra")?;
    core::ptr::write_bytes((extra_phys + hhdm) as *mut u8, 0, 4096);
    let hdr_phys = extra_phys;
    let status_phys = extra_phys + 256;
    let hdr = (hdr_phys + hhdm) as *mut BlkReqHdr;
    (*hdr).type_ = VIRTIO_BLK_T_FLUSH;
    (*hdr).ioprio = 0;
    (*hdr).sector = 0;
    *((status_phys + hhdm) as *mut u8) = 0xff;

    let descs = queue as *mut VRingDesc;
    (*descs.add(0)) = VRingDesc {
        addr: hdr_phys,
        len: core::mem::size_of::<BlkReqHdr>() as u32,
        flags: VRING_DESC_F_NEXT,
        next: 1,
    };
    (*descs.add(1)) = VRingDesc {
        addr: status_phys,
        len: 1,
        flags: VRING_DESC_F_WRITE,
        next: 0,
    };

    let avail = queue.add(desc_bytes) as *mut VRingAvail;
    let avail_ring = (avail as *mut u8).add(4) as *mut u16;
    (*avail).flags = 0;
    *avail_ring = 0;
    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
    (*avail).idx = 1;

    let used = queue.add(used_off) as *mut VRingUsed;
    let used_idx_start = (*used).idx;

    legacy_io::write_queue_pfn(iobase, (queue_phys / 4096) as u32);
    legacy_io::write_status(iobase, ACKNOWLEDGE | DRIVER | DRIVER_OK);
    if legacy_io::read_status(iobase) & FAILED != 0 {
        return Err("device failed");
    }

    crate::interrupt::clear_virtio_irq();
    legacy_io::notify(iobase, 0);

    let mut spins = 0u32;
    while (*used).idx == used_idx_start {
        let _ = crate::interrupt::take_virtio_irq();
        let _ = legacy_io::read_isr(iobase);
        spins = spins.wrapping_add(1);
        if spins > 50_000_000 {
            return Err("flush timeout");
        }
        core::hint::spin_loop();
    }
    let _ = legacy_io::read_isr(iobase);
    let st = *((status_phys + hhdm) as *const u8);
    if st != VIRTIO_BLK_S_OK {
        return Err("flush status");
    }
    Ok(true)
}

use core::fmt::Write;

/// Log MBR boot signature and four partition entries from a 512-byte sector 0 buffer.
pub fn log_mbr<W: Write>(out: &mut W, sector: &[u8]) {
    if sector.len() < 512 {
        let _ = writeln!(out, "mbr: short");
        return;
    }
    let sig = u16::from_le_bytes([sector[510], sector[511]]);
    let _ = writeln!(out, "mbr: sector0 sig=0x{sig:04x}");
    if sig == 0xAA55 {
        let _ = writeln!(out, "mbr: sig_ok");
    }
    for i in 0..4 {
        let off = 0x1BE + i * 16;
        let p = &sector[off..off + 16];
        let status = p[0];
        let start = u32::from_le_bytes([p[8], p[9], p[10], p[11]]);
        let size = u32::from_le_bytes([p[12], p[13], p[14], p[15]]);
        let _ = writeln!(
            out,
            "mbr: part{i} status=0x{status:02x} start={start} size={size}"
        );
    }
    let _ = writeln!(out, "mbr: peek_ok");
}
