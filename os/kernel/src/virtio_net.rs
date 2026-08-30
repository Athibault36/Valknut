//! Legacy virtio-net: TX + RX smoke (ARP to SLIRP gateway).

use crate::pci::{self, legacy_io};
use crate::phys::FrameBump;

const ACKNOWLEDGE: u8 = 1;
const DRIVER: u8 = 2;
const DRIVER_OK: u8 = 4;
const FAILED: u8 = 128;

const VRING_DESC_F_NEXT: u16 = 1;
const VRING_DESC_F_WRITE: u16 = 2;

const CONFIG_MAC: u16 = 20;

/// Legacy virtio_net_hdr without MRG_RXBUF (10 bytes).
#[repr(C)]
struct NetHdr {
    flags: u8,
    gso_type: u8,
    hdr_len: u16,
    gso_size: u16,
    csum_start: u16,
    csum_offset: u16,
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

#[repr(C)]
struct VRingUsedElem {
    id: u32,
    len: u32,
}

fn align_up(v: usize, a: usize) -> usize {
    (v + a - 1) & !(a - 1)
}

unsafe fn read_mac(iobase: u16) -> [u8; 6] {
    let mut m = [0u8; 6];
    for i in 0..6u16 {
        m[i as usize] = legacy_io::read_config_u8(iobase, i);
    }
    m
}

/// Public MAC read for boot smoke (legacy config @ +20).
pub unsafe fn mac_address(iobase: u16) -> [u8; 6] {
    read_mac(iobase)
}

unsafe fn setup_queue(
    iobase: u16,
    index: u16,
    frames: &mut FrameBump,
    hhdm: u64,
) -> Result<(*mut u8, usize, usize), &'static str> {
    legacy_io::select_queue(iobase, index);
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
    legacy_io::write_queue_pfn(iobase, (queue_phys / 4096) as u32);
    Ok((queue, desc_bytes, used_off))
}

fn build_arp_request(mac: &[u8; 6]) -> [u8; 42] {
    let mut f = [0u8; 42];
    // Ethernet
    f[0..6].copy_from_slice(&[0xff, 0xff, 0xff, 0xff, 0xff, 0xff]);
    f[6..12].copy_from_slice(mac);
    f[12] = 0x08;
    f[13] = 0x06;
    // ARP
    f[14] = 0x00;
    f[15] = 0x01; // htype Ethernet
    f[16] = 0x08;
    f[17] = 0x00; // ipv4
    f[18] = 6;
    f[19] = 4;
    f[20] = 0x00;
    f[21] = 0x01; // request
    f[22..28].copy_from_slice(mac);
    f[28..32].copy_from_slice(&[10, 0, 2, 15]); // spa
    // tha zeros
    f[38..42].copy_from_slice(&[10, 0, 2, 2]); // tpa gateway
    f
}

/// RX + TX smoke: ARP request to 10.0.2.2, wait for reply.
/// Returns (rx_len, irq_hit).
pub unsafe fn net_smoke(
    bus: u8,
    device: u8,
    function: u8,
    iobase: u16,
    frames: &mut FrameBump,
    hhdm: u64,
) -> Result<(u32, bool), &'static str> {
    pci::enable_bus_master(bus, device, function);
    let irq = pci::interrupt_line(bus, device, function);
    crate::interrupt::enable_virtio_irq(irq);

    legacy_io::write_status(iobase, 0);
    legacy_io::write_status(iobase, ACKNOWLEDGE);
    legacy_io::write_status(iobase, ACKNOWLEDGE | DRIVER);
    let _host = legacy_io::read_features(iobase);
    legacy_io::write_guest_features(iobase, 0);

    let mac = read_mac(iobase);
    let _ = CONFIG_MAC;

    let (rx_q, rx_desc_bytes, rx_used_off) = setup_queue(iobase, 0, frames, hhdm)?;
    let rx_buf_phys = frames.alloc_frame().ok_or("no rx frame")?;
    let rx_buf = (rx_buf_phys + hhdm) as *mut u8;
    core::ptr::write_bytes(rx_buf, 0, 4096);
    let rx_descs = rx_q as *mut VRingDesc;
    (*rx_descs.add(0)) = VRingDesc {
        addr: rx_buf_phys,
        len: 2048,
        flags: VRING_DESC_F_WRITE,
        next: 0,
    };
    let rx_avail = rx_q.add(rx_desc_bytes) as *mut VRingAvail;
    let rx_ring = (rx_avail as *mut u8).add(4) as *mut u16;
    (*rx_avail).flags = 0;
    *rx_ring = 0;
    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
    (*rx_avail).idx = 1;

    let (tx_q, tx_desc_bytes, tx_used_off) = setup_queue(iobase, 1, frames, hhdm)?;

    let extra_phys = frames.alloc_frame().ok_or("no extra frame")?;
    core::ptr::write_bytes((extra_phys + hhdm) as *mut u8, 0, 4096);

    let hdr_phys = extra_phys;
    let pkt_phys = extra_phys + 64;
    let hdr = (hdr_phys + hhdm) as *mut NetHdr;
    *hdr = NetHdr {
        flags: 0,
        gso_type: 0,
        hdr_len: 0,
        gso_size: 0,
        csum_start: 0,
        csum_offset: 0,
    };

    let arp = build_arp_request(&mac);
    let pkt = (pkt_phys + hhdm) as *mut u8;
    // Pad to 60-byte Ethernet minimum.
    core::ptr::write_bytes(pkt, 0, 60);
    core::ptr::copy_nonoverlapping(arp.as_ptr(), pkt, arp.len());

    let tx_descs = tx_q as *mut VRingDesc;
    (*tx_descs.add(0)) = VRingDesc {
        addr: hdr_phys,
        len: core::mem::size_of::<NetHdr>() as u32,
        flags: VRING_DESC_F_NEXT,
        next: 1,
    };
    (*tx_descs.add(1)) = VRingDesc {
        addr: pkt_phys,
        len: 60,
        flags: 0,
        next: 0,
    };

    let tx_avail = tx_q.add(tx_desc_bytes) as *mut VRingAvail;
    let tx_ring = (tx_avail as *mut u8).add(4) as *mut u16;
    (*tx_avail).flags = 0;
    *tx_ring = 0;
    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
    (*tx_avail).idx = 1;

    let tx_used = tx_q.add(tx_used_off) as *mut VRingUsed;
    let rx_used = rx_q.add(rx_used_off) as *mut VRingUsed;
    let tx_start = (*tx_used).idx;
    let rx_start = (*rx_used).idx;

    legacy_io::write_status(iobase, ACKNOWLEDGE | DRIVER | DRIVER_OK);
    if legacy_io::read_status(iobase) & FAILED != 0 {
        return Err("device failed");
    }

    crate::interrupt::clear_virtio_irq();
    legacy_io::notify(iobase, 0);
    legacy_io::notify(iobase, 1);

    let mut spins = 0u32;
    let mut irq_hit = false;
    while (*tx_used).idx == tx_start {
        if crate::interrupt::take_virtio_irq() {
            irq_hit = true;
            let _ = legacy_io::read_isr(iobase);
        }
        spins = spins.wrapping_add(1);
        if spins > 50_000_000 {
            return Err("tx timeout");
        }
        core::hint::spin_loop();
    }
    if crate::interrupt::take_virtio_irq() {
        irq_hit = true;
    }
    let _ = legacy_io::read_isr(iobase);

    spins = 0;
    while (*rx_used).idx == rx_start {
        if crate::interrupt::take_virtio_irq() {
            irq_hit = true;
            let _ = legacy_io::read_isr(iobase);
        }
        spins = spins.wrapping_add(1);
        if spins > 200_000_000 {
            return Err("rx timeout");
        }
        core::hint::spin_loop();
    }
    if crate::interrupt::take_virtio_irq() {
        irq_hit = true;
    }
    let _ = legacy_io::read_isr(iobase);

    let elems = (rx_used as *mut u8).add(4) as *const VRingUsedElem;
    let len = (*elems).len;
    if len < 10 + 14 {
        return Err("rx short");
    }
    Ok((len, irq_hit))
}

/// Back-compat wrapper used by older call sites.
pub unsafe fn tx_smoke(
    bus: u8,
    device: u8,
    function: u8,
    iobase: u16,
    frames: &mut FrameBump,
    hhdm: u64,
) -> Result<(), &'static str> {
    net_smoke(bus, device, function, iobase, frames, hhdm).map(|_| ())
}
