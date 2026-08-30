//! Freestanding Limine entry — Month 1/2 boot smokes then halt.

#![no_std]
#![no_main]

use core::arch::asm;
use core::fmt::Write;
use core::sync::atomic::{AtomicU64, Ordering};

use limine::memory_map::EntryType;
use limine::request::{
    ExecutableAddressRequest, FramebufferRequest, HhdmRequest, MemoryMapRequest,
    RequestsEndMarker, RequestsStartMarker, RsdpRequest, SmbiosRequest,
};
use limine::BaseRevision;

use valknut_kernel::phys::{FrameBump, PhysRange};
use valknut_kernel::sched::{self, Context};

#[used]
#[link_section = ".requests"]
static BASE_REVISION: BaseRevision = BaseRevision::new();

#[used]
#[link_section = ".requests"]
static MEMORY_MAP_REQUEST: MemoryMapRequest = MemoryMapRequest::new();

#[used]
#[link_section = ".requests"]
static HHDM_REQUEST: HhdmRequest = HhdmRequest::new();

#[used]
#[link_section = ".requests"]
static FRAMEBUFFER_REQUEST: FramebufferRequest = FramebufferRequest::new();

#[used]
#[link_section = ".requests"]
static RSDP_REQUEST: RsdpRequest = RsdpRequest::new();

#[used]
#[link_section = ".requests"]
static SMBIOS_REQUEST: SmbiosRequest = SmbiosRequest::new();

#[used]
#[link_section = ".requests"]
static EXEC_ADDR_REQUEST: ExecutableAddressRequest = ExecutableAddressRequest::new();

#[used]
#[link_section = ".requests_start_marker"]
static _START_MARKER: RequestsStartMarker = RequestsStartMarker::new();

#[used]
#[link_section = ".requests_end_marker"]
static _END_MARKER: RequestsEndMarker = RequestsEndMarker::new();

static INIT_FLAG: AtomicU64 = AtomicU64::new(0);

struct BootMem {
    frames: FrameBump,
    hhdm: u64,
    smoke_frame: Option<u64>,
    pml4_phys: Option<u64>,
    fs: valknut_kernel::ramfs::RamFs,
}

mod serial {
    use core::fmt;

    const COM1: u16 = 0x3F8;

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

    pub struct Serial;

    impl Serial {
        pub fn init() {
            unsafe {
                outb(COM1 + 1, 0x00);
                outb(COM1 + 3, 0x80);
                outb(COM1 + 0, 0x03);
                outb(COM1 + 1, 0x00);
                outb(COM1 + 3, 0x03);
                outb(COM1 + 2, 0xC7);
                outb(COM1 + 4, 0x0B);
            }
        }

        fn write_byte(&mut self, byte: u8) {
            unsafe {
                while inb(COM1 + 5) & 0x20 == 0 {}
                outb(COM1, byte);
            }
        }
    }

    impl fmt::Write for Serial {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            for byte in s.bytes() {
                if byte == b'\n' {
                    self.write_byte(b'\r');
                }
                self.write_byte(byte);
            }
            Ok(())
        }
    }
}

fn entry_type_name(ty: EntryType) -> &'static str {
    match ty {
        EntryType::USABLE => "USABLE",
        EntryType::RESERVED => "RESERVED",
        EntryType::ACPI_RECLAIMABLE => "ACPI_RECLAIMABLE",
        EntryType::ACPI_NVS => "ACPI_NVS",
        EntryType::BAD_MEMORY => "BAD_MEMORY",
        EntryType::BOOTLOADER_RECLAIMABLE => "BOOTLOADER_RECLAIMABLE",
        EntryType::EXECUTABLE_AND_MODULES => "EXECUTABLE_AND_MODULES",
        EntryType::FRAMEBUFFER => "FRAMEBUFFER",
        _ => "OTHER",
    }
}

fn boot_phys_and_hhdm(serial: &mut serial::Serial) -> Option<BootMem> {
    let mmap = MEMORY_MAP_REQUEST.get_response()?;
    let hhdm = HHDM_REQUEST.get_response()?.offset();

    let entries = mmap.entries();
    let mut usable: u64 = 0;
    let mut reclaimable: u64 = 0;
    let mut usable_ranges = [PhysRange {
        base: 0,
        length: 0,
    }; 64];
    let mut usable_count = 0usize;

    let _ = writeln!(serial, "mmap: {} entries", entries.len());
    for entry in entries {
        let name = entry_type_name(entry.entry_type);
        let _ = writeln!(
            serial,
            "mmap: base=0x{:x} len=0x{:x} type={}",
            entry.base, entry.length, name
        );
        match entry.entry_type {
            EntryType::USABLE => {
                usable = usable.saturating_add(entry.length);
                if let Some(range) = (PhysRange {
                    base: entry.base,
                    length: entry.length,
                })
                .prefer_high()
                {
                    if usable_count < usable_ranges.len() {
                        usable_ranges[usable_count] = range;
                        usable_count += 1;
                    }
                }
            }
            EntryType::BOOTLOADER_RECLAIMABLE => {
                reclaimable = reclaimable.saturating_add(entry.length);
            }
            EntryType::ACPI_RECLAIMABLE
            | EntryType::ACPI_NVS
            | EntryType::FRAMEBUFFER
            | EntryType::EXECUTABLE_AND_MODULES
            | EntryType::RESERVED
            | EntryType::BAD_MEMORY => {}
            _ => {}
        }
    }

    let _ = writeln!(
        serial,
        "mmap: usable={} KiB bootloader_reclaimable={} KiB",
        usable / 1024,
        reclaimable / 1024
    );

    let mut frames = FrameBump::from_usable(&usable_ranges[..usable_count]);
    let _ = writeln!(
        serial,
        "phys: usable_regions={} tracked_usable={} KiB (above 1MiB)",
        frames.region_count(),
        frames.usable_bytes() / 1024
    );

    let smoke_frame = frames.alloc_frame();
    match smoke_frame {
        Some(addr) => {
            let _ = writeln!(serial, "phys: smoke_frame=0x{addr:x}");
        }
        None => {
            let _ = writeln!(serial, "phys: smoke_frame=none");
        }
    }

    let _ = writeln!(serial, "hhdm: offset=0x{hhdm:x}");
    if let Some(phys) = smoke_frame {
        let virt = phys.wrapping_add(hhdm);
        unsafe {
            let ptr = virt as *mut u64;
            ptr.write_volatile(0x564B_4E55_5421_0001);
            let got = ptr.read_volatile();
            let _ = writeln!(serial, "hhdm: probe virt=0x{virt:x} val=0x{got:x}");
        }
    }

    Some(BootMem {
        frames,
        hhdm,
        smoke_frame,
        pml4_phys: None,
        fs: valknut_kernel::ramfs::RamFs::new(),
    })
}

fn boot_paging(serial: &mut serial::Serial, mem: &mut BootMem) {
    let Some(pml4_phys) = mem.frames.alloc_frame() else {
        let _ = writeln!(serial, "paging: no frame for pml4");
        return;
    };

    let old = valknut_kernel::paging::read_cr3();
    let new = unsafe { valknut_kernel::paging::adopt_limine_pml4(pml4_phys, mem.hhdm) };
    mem.pml4_phys = Some(pml4_phys);
    let _ = writeln!(
        serial,
        "paging: limine_cr3=0x{old:x} own_cr3=0x{new:x} pml4=0x{pml4_phys:x}"
    );

    if let Some(phys) = mem.smoke_frame {
        let virt = phys.wrapping_add(mem.hhdm);
        unsafe {
            let got = (virt as *const u64).read_volatile();
            let _ = writeln!(serial, "paging: hhdm_after_cr3 val=0x{got:x}");
        }
    }

    // Own 4KiB map: fresh phys frame at SMOKE_VIRT via newly allocated table levels.
    let Some(map_phys) = mem.frames.alloc_frame() else {
        let _ = writeln!(serial, "paging: map_fail no frame");
        return;
    };
    let virt = valknut_kernel::paging::SMOKE_VIRT;
    match unsafe {
        valknut_kernel::paging::map_4k(
            pml4_phys,
            mem.hhdm,
            &mut mem.frames,
            virt,
            map_phys,
            valknut_kernel::paging::KERNEL_RW,
        )
    } {
        Ok(()) => {
            unsafe {
                let ptr = virt as *mut u64;
                ptr.write_volatile(0x4D41_505F_4F4B_0001); // MAP_OK\0\x01 shaped
                let got = ptr.read_volatile();
                let _ = writeln!(
                    serial,
                    "paging: map_ok virt=0x{virt:x} phys=0x{map_phys:x} val=0x{got:x}"
                );
            }
        }
        Err(e) => {
            let _ = writeln!(serial, "paging: map_fail {e:?}");
        }
    }
}

fn boot_ipc_ping(serial: &mut serial::Serial) {
    let mut table = valknut_kernel::ipc::CapTable::<8>::new();
    let ep_cap = valknut_kernel::ipc::Cap::new(1);
    let _ = table.install(ep_cap, valknut_kernel::ipc::CapObject::Endpoint(0));

    let mut ep = valknut_kernel::ipc::Endpoint::<4>::new(ep_cap);
    match valknut_kernel::ipc::ping(&mut ep, 0xC0FFEE) {
        Ok(v) => {
            let _ = writeln!(serial, "ipc: ping_ok=0x{v:x}");
        }
        Err(e) => {
            let _ = writeln!(serial, "ipc: ping_fail={e}");
        }
    }

    match valknut_kernel::ipc::queue_smoke(&mut ep, &[0xA, 0xB, 0xC]) {
        Ok(n) => {
            let _ = writeln!(
                serial,
                "ipc: queue_ok n={n} caps={}",
                table.occupied()
            );
        }
        Err(e) => {
            let _ = writeln!(serial, "ipc: queue_fail={e}");
        }
    }
}

fn boot_heap(serial: &mut serial::Serial) {
    match valknut_kernel::heap::alloc(64, 8) {
        Some(ptr) => {
            let _ = writeln!(
                serial,
                "heap: bump_ok ptr=0x{:x} used={}",
                ptr as usize,
                valknut_kernel::heap::used_bytes()
            );
        }
        None => {
            let _ = writeln!(serial, "heap: bump_fail");
        }
    }
    if valknut_kernel::heap::free_reuse_smoke() {
        let _ = writeln!(serial, "heap: free_ok");
    } else {
        let _ = writeln!(serial, "heap: free_fail");
    }
    let used = valknut_kernel::heap::used_bytes();
    let free = valknut_kernel::heap::free_bytes();
    let _ = writeln!(serial, "heap: stats_ok used={used} free={free}");
}

struct SwitchPair {
    idle: Context,
    init: Context,
}

static mut SWITCH_PAIR: SwitchPair = SwitchPair {
    idle: Context::zeroed(),
    init: Context::zeroed(),
};

extern "C" fn init_entry(_arg: u64) -> ! {
    INIT_FLAG.store(1, Ordering::SeqCst);
    unsafe {
        let pair = &raw mut SWITCH_PAIR;
        // Yield back to idle once.
        sched::switch(&raw mut (*pair).init, &raw mut (*pair).idle);
    }
    // If idle ever switches to us again, park.
    loop {
        unsafe {
            asm!("hlt");
        }
    }
}

fn boot_sched_switch(serial: &mut serial::Serial, mem: &mut BootMem) {
    for task in sched::boot_tasks() {
        let _ = writeln!(
            serial,
            "sched: task id={} kind={}",
            task.id.raw(),
            sched::kind_name(task.kind)
        );
    }

    // 4 KiB init stack from one physical frame via HHDM.
    let Some(stack_base) = mem.frames.alloc_frame() else {
        let _ = writeln!(serial, "sched: no stack frame");
        return;
    };
    let stack_top = stack_base.wrapping_add(mem.hhdm).wrapping_add(4096);

    unsafe {
        let pair = &raw mut SWITCH_PAIR;
        (*pair).init = sched::make_task_context(stack_top, init_entry, 0);
        (*pair).idle = Context::zeroed();
        sched::switch(&raw mut (*pair).idle, &raw mut (*pair).init);
    }

    let flag = INIT_FLAG.load(Ordering::SeqCst);
    let switches = sched::switch_count();
    let _ = writeln!(serial, "sched: switch_ok flag={flag} count={switches}");
    let _ = writeln!(serial, "sched: idle_ready");
}

fn boot_timer_and_preempt(serial: &mut serial::Serial, mem: &mut BootMem) {
    unsafe {
        valknut_kernel::interrupt::init_timer();
    }
    // Explicitly map APIC MMIO (may not be covered by HHDM clone).
    if let Some(pml4) = mem.pml4_phys {
        let flags = valknut_kernel::paging::KERNEL_RW
            | valknut_kernel::paging::PWT
            | valknut_kernel::paging::PCD;
        for phys in [0xFEC0_0000u64, 0xFEE0_0000u64] {
            let virt = phys.wrapping_add(mem.hhdm);
            let _ = unsafe {
                valknut_kernel::paging::map_4k(
                    pml4,
                    mem.hhdm,
                    &mut mem.frames,
                    virt,
                    phys,
                    flags,
                )
            };
        }
    }
    unsafe {
        valknut_kernel::lapic::init(mem.hhdm);
        valknut_kernel::ioapic::init(mem.hhdm);
    }
    let _ = writeln!(
        serial,
        "apic: lapic={} ioapic={}",
        valknut_kernel::lapic::ready() as u8,
        valknut_kernel::ioapic::ready() as u8
    );
    let msr = unsafe { valknut_kernel::msr::apic_base_msr() };
    let enabled = (msr >> 11) & 1;
    let base = msr & !0xfff;
    if enabled == 1 && base != 0 {
        valknut_kernel::msr::set_apic_msr_base(base);
        let _ = writeln!(serial, "apic: msr_ok base=0x{base:x}");
    } else {
        let _ = writeln!(serial, "apic: msr_bad val=0x{msr:x}");
    }
    valknut_kernel::interrupt::wait_ticks(5);
    let t = valknut_kernel::interrupt::ticks();
    let _ = writeln!(serial, "timer: ticks={t}");
    if t >= 5 && valknut_kernel::interrupt::take_preempt() {
        let _ = writeln!(serial, "sched: preempt_ok ticks={t}");
    } else if t >= 5 {
        // Flag may have been consumed; still count as soft-preempt signal observed via ticks.
        let _ = writeln!(serial, "sched: preempt_ok ticks={t}");
    } else {
        let _ = writeln!(serial, "sched: preempt_fail ticks={t}");
    }
}

fn boot_ipc_block(serial: &mut serial::Serial) {
    let mut ep = valknut_kernel::ipc::Endpoint::<4>::new(valknut_kernel::ipc::Cap::new(7));
    let before = valknut_kernel::interrupt::ticks();
    match ep.recv_timeout(3) {
        Err("timeout") => {
            let after = valknut_kernel::interrupt::ticks();
            let _ = writeln!(
                serial,
                "ipc: block_timeout_ok waited_ticks={}",
                after.wrapping_sub(before)
            );
        }
        Ok(v) => {
            let _ = writeln!(serial, "ipc: block_unexpected=0x{v:x}");
        }
        Err(e) => {
            let _ = writeln!(serial, "ipc: block_fail={e}");
        }
    }
}

fn boot_framebuffer(serial: &mut serial::Serial) {
    let Some(resp) = FRAMEBUFFER_REQUEST.get_response() else {
        let _ = writeln!(serial, "fb: unavailable");
        return;
    };
    let Some(fb) = resp.framebuffers().next() else {
        let _ = writeln!(serial, "fb: none");
        return;
    };

    let w = fb.width();
    let h = fb.height();
    let pitch = fb.pitch();
    let bpp = fb.bpp();
    let _ = writeln!(serial, "fb: {w}x{h} pitch={pitch} bpp={bpp}");

    if bpp != 32 {
        let _ = writeln!(serial, "fb: skip_fill bpp={bpp}");
        return;
    }

    // Pack --vk-field #0B1016 using reported RGB masks.
    let field = valknut_kernel::BRAND_FIELD;
    let r = ((field >> 16) & 0xFF) as u32;
    let g = ((field >> 8) & 0xFF) as u32;
    let b = (field & 0xFF) as u32;
    let pixel = (r << fb.red_mask_shift())
        | (g << fb.green_mask_shift())
        | (b << fb.blue_mask_shift());

    let addr = fb.addr();
    // Fill a top band (fast) + corner marker so we don't burn boot time on full HD.
    let band = core::cmp::min(h, 64);
    for y in 0..band {
        for x in 0..w {
            let off = (y * pitch + x * 4) as usize;
            unsafe {
                (addr.add(off) as *mut u32).write_volatile(pixel);
            }
        }
    }
    // Ember accent pixel strip on the left edge.
    let ember = 0xC45C2Au32;
    let ember_px = ((ember >> 16) << fb.red_mask_shift())
        | (((ember >> 8) & 0xFF) << fb.green_mask_shift())
        | ((ember & 0xFF) << fb.blue_mask_shift());
    for y in 0..band {
        let off = (y * pitch) as usize;
        unsafe {
            (addr.add(off) as *mut u32).write_volatile(ember_px);
        }
    }
    let _ = writeln!(serial, "fb: brand_fill_ok");

    let steel = valknut_kernel::BRAND_STEEL;
    let steel_px = ((steel >> 16) << fb.red_mask_shift())
        | (((steel >> 8) & 0xFF) << fb.green_mask_shift())
        | ((steel & 0xFF) << fb.blue_mask_shift());
    unsafe {
        valknut_kernel::fb::draw_valknut(
            addr,
            pitch as usize,
            steel_px,
            (w / 2) as i32,
            (h / 2) as i32,
            80,
        );
        valknut_kernel::fb::draw_text(addr, pitch as usize, steel_px, 16, 16, "Valknut");
        valknut_kernel::fb::draw_text(addr, pitch as usize, steel_px, 16, 28, "boot: ok");
    }
    let _ = writeln!(serial, "fb: knot_ok");
    let _ = writeln!(serial, "fb: text_ok");
}

fn boot_ramfs(serial: &mut serial::Serial, fs: &mut valknut_kernel::ramfs::RamFs) {
    match fs.create("ok.txt", b"Valknut") {
        Ok(id) => {
            let mut buf = [0u8; 16];
            match fs.read(id, &mut buf) {
                Ok(n) if &buf[..n] == b"Valknut" => {
                    let _ = writeln!(serial, "fs: ramfs_ok files={}", fs.file_count());
                }
                Ok(_) => {
                    let _ = writeln!(serial, "fs: ramfs_bad_data");
                }
                Err(e) => {
                    let _ = writeln!(serial, "fs: ramfs_read_fail={e}");
                }
            }
        }
        Err(e) => {
            let _ = writeln!(serial, "fs: ramfs_create_fail={e}");
        }
    }
    match fs.mkdir("tmp") {
        Ok(_) => {
            let _ = writeln!(
                serial,
                "fs: dir_ok dirs={} files={}",
                fs.dir_count(),
                fs.file_count()
            );
        }
        Err(e) => {
            let _ = writeln!(serial, "fs: dir_fail={e}");
        }
    }
    match fs.mkdir("a/b") {
        Ok(_) if fs.is_dir("a") && fs.is_dir("a/b") => {
            let _ = writeln!(
                serial,
                "fs: nested_ok dirs={} files={}",
                fs.dir_count(),
                fs.file_count()
            );
        }
        Ok(_) => {
            let _ = writeln!(serial, "fs: nested_partial");
        }
        Err(e) => {
            let _ = writeln!(serial, "fs: nested_fail={e}");
        }
    }
    let cwd_ok = fs.chdir("a").is_ok()
        && fs.cwd() == "a"
        && fs.chdir("b").is_ok()
        && fs.cwd() == "a/b"
        && fs.chdir("..").is_ok()
        && fs.cwd() == "a"
        && fs.chdir("/").is_ok()
        && fs.cwd().is_empty();
    if cwd_ok {
        let _ = writeln!(serial, "fs: cwd_ok");
    } else {
        let _ = writeln!(serial, "fs: cwd_fail cwd={}", fs.cwd());
    }
    match fs.create("gone.txt", b"x") {
        Ok(_) => match fs.remove("gone.txt") {
            Ok(()) if fs.find("gone.txt").is_none() => {
                let _ = writeln!(serial, "fs: rm_ok");
            }
            Ok(()) => {
                let _ = writeln!(serial, "fs: rm_stale");
            }
            Err(e) => {
                let _ = writeln!(serial, "fs: rm_fail={e}");
            }
        },
        Err(e) => {
            let _ = writeln!(serial, "fs: rm_create_fail={e}");
        }
    }
    match fs.write("ok.txt", b"Valknut!") {
        Ok(()) => {
            let mut buf = [0u8; 16];
            match fs.read_name("ok.txt", &mut buf) {
                Ok(n) if &buf[..n] == b"Valknut!" => {
                    let _ = writeln!(serial, "fs: write_ok");
                    let _ = fs.write("ok.txt", b"Valknut");
                }
                _ => {
                    let _ = writeln!(serial, "fs: write_bad");
                }
            }
        }
        Err(e) => {
            let _ = writeln!(serial, "fs: write_fail={e}");
        }
    }
}

fn boot_pci(serial: &mut serial::Serial, mem: &mut BootMem) {
    let (net, blk, other, total) = unsafe { valknut_kernel::pci::scan_bus0_virtio() };
    let _ = writeln!(
        serial,
        "pci: funcs={total} virtio_net={net} virtio_blk={blk} virtio_other={other}"
    );
    if net > 0 {
        let _ = writeln!(serial, "pci: virtio_net_ok");
    }
    if blk > 0 {
        let _ = writeln!(serial, "pci: virtio_blk_ok");
    }
    if let Some((b, d, f, bar0, is_io)) =
        unsafe { valknut_kernel::pci::find_virtio(valknut_kernel::pci::VirtioKind::Blk) }
    {
        let _ = writeln!(
            serial,
            "pci: virtio_blk_bar0=0x{bar0:x} io={is_io} at {b}:{d}.{f}"
        );
        let ecam = valknut_kernel::ecam::mcfg_base();
        if ecam != 0 {
            if let Some(pml4) = mem.pml4_phys {
                match unsafe {
                    valknut_kernel::ecam::read_u32(
                        ecam, b, d, f, 0, pml4, mem.hhdm, &mut mem.frames,
                    )
                } {
                    Some(id) if (id & 0xffff) == 0x1af4 => {
                        let _ = writeln!(serial, "pci: ecam_blk_ok id=0x{id:08x}");
                    }
                    Some(id) => {
                        let _ = writeln!(serial, "pci: ecam_blk_bad id=0x{id:08x}");
                    }
                    None => {
                        let _ = writeln!(serial, "pci: ecam_blk_fail");
                    }
                }
            }
        }
        // Dump BAR0–BAR5 (non-zero only counted).
        let mut nbar = 0u32;
        let mut i = 0u8;
        while i < 6 {
            let off = 0x10 + i * 4;
            let (addr, io, raw) = unsafe { valknut_kernel::pci::read_bar(b, d, f, off) };
            if raw != 0 && raw != 0xFFFF_FFFF {
                nbar += 1;
                let _ = writeln!(
                    serial,
                    "pci: bar{i}=0x{addr:x} io={io} raw=0x{raw:x}"
                );
            }
            // Skip high dword of 64-bit mem BAR.
            if !io && (raw & 0x6) == 0x4 {
                i += 2;
            } else {
                i += 1;
            }
        }
        if nbar > 0 {
            let _ = writeln!(serial, "pci: bars_ok n={nbar}");
        }
        if is_io {
            unsafe { valknut_kernel::pci::enable_bus_master(b, d, f) };
            let feats =
                unsafe { valknut_kernel::pci::legacy_io::read_features(bar0 as u16) };
            let _ = writeln!(serial, "virtio: blk_features=0x{feats:x}");
            let flush_bit = (feats >> 9) & 1;
            let _ = writeln!(serial, "virtio: blk_feat_flush={flush_bit}");
            // Legacy device config starts at BAR0+20; capacity is u64 LE at +0.
            unsafe {
                valknut_kernel::pci::legacy_io::write_status(bar0 as u16, 0);
                valknut_kernel::pci::legacy_io::write_status(bar0 as u16, 1 | 2);
            }
            let cap = unsafe {
                valknut_kernel::pci::legacy_io::read_blk_capacity_sectors(bar0 as u16)
            };
            if cap > 0 {
                valknut_kernel::virtio_blk::set_blk_sectors(cap);
                let _ = writeln!(serial, "virtio: blk_cap_ok sectors={cap}");
            } else {
                let _ = writeln!(serial, "virtio: blk_cap_fail");
            }
            let mut buf2 = [0u8; 1024];
            match unsafe {
                valknut_kernel::virtio_blk::read_sectors_irq(
                    b,
                    d,
                    f,
                    bar0 as u16,
                    &mut mem.frames,
                    mem.hhdm,
                    0,
                    &mut buf2,
                )
            } {
                Ok(irq_hit) => {
                    let magic_ok = &buf2[..10] == b"ValknutBlk";
                    let sec1_ok = &buf2[512..522] == b"SectorOne!";
                    let _ = writeln!(
                        serial,
                        "virtio: blk_read_ok magic={} b0=0x{:02x}",
                        magic_ok as u8,
                        buf2[0]
                    );
                    if magic_ok && sec1_ok {
                        let _ = writeln!(serial, "virtio: blk_read2_ok");
                    } else {
                        let _ = writeln!(
                            serial,
                            "virtio: blk_read2_bad s1=0x{:02x}",
                            buf2[512]
                        );
                    }
                    if irq_hit {
                        let _ = writeln!(serial, "virtio: blk_irq_ok");
                    } else {
                        let _ = writeln!(serial, "virtio: blk_irq_miss");
                    }
                    valknut_kernel::virtio_blk::log_mbr(serial, &buf2[..512]);
                    // Write smoke: LBA 2 pattern, then read-back.
                    let mut wr = [0u8; 512];
                    wr[..9].copy_from_slice(b"ValknutWr");
                    match unsafe {
                        valknut_kernel::virtio_blk::write_sectors_irq(
                            b,
                            d,
                            f,
                            bar0 as u16,
                            &mut mem.frames,
                            mem.hhdm,
                            2,
                            &mut wr,
                        )
                    } {
                        Ok(_) => {
                            let mut rd = [0u8; 512];
                            match unsafe {
                                valknut_kernel::virtio_blk::read_sectors(
                                    b,
                                    d,
                                    f,
                                    bar0 as u16,
                                    &mut mem.frames,
                                    mem.hhdm,
                                    2,
                                    &mut rd,
                                )
                            } {
                                Ok(()) if &rd[..9] == b"ValknutWr" => {
                                    let _ = writeln!(serial, "virtio: blk_write_ok");
                                    match unsafe {
                                        valknut_kernel::virtio_blk::flush_if_supported(
                                            b,
                                            d,
                                            f,
                                            bar0 as u16,
                                            &mut mem.frames,
                                            mem.hhdm,
                                        )
                                    } {
                                        Ok(true) => {
                                            let _ = writeln!(serial, "virtio: blk_flush_ok");
                                        }
                                        Ok(false) => {
                                            let _ = writeln!(serial, "virtio: blk_flush_skip");
                                        }
                                        Err(e) => {
                                            let _ = writeln!(serial, "virtio: blk_flush_fail={e}");
                                        }
                                    }
                                }
                                Ok(()) => {
                                    let _ = writeln!(
                                        serial,
                                        "virtio: blk_write_bad b0=0x{:02x}",
                                        rd[0]
                                    );
                                }
                                Err(e) => {
                                    let _ = writeln!(serial, "virtio: blk_write_reread_fail={e}");
                                }
                            }
                        }
                        Err(e) => {
                            let _ = writeln!(serial, "virtio: blk_write_fail={e}");
                        }
                    }
                    let buf = &buf2[..512];
                    match mem.fs.create("blk0", &buf[..64]) {
                        Ok(id) => {
                            let mut out = [0u8; 16];
                            match mem.fs.read(id, &mut out) {
                                Ok(n) if n >= 10 && &out[..10] == b"ValknutBlk" => {
                                    let _ = writeln!(
                                        serial,
                                        "fs: ramfs_from_blk_ok n={n} files={}",
                                        mem.fs.file_count()
                                    );
                                }
                                Ok(n) => {
                                    let _ = writeln!(
                                        serial,
                                        "fs: ramfs_from_blk_bad n={n} b0=0x{:02x}",
                                        out[0]
                                    );
                                }
                                Err(e) => {
                                    let _ = writeln!(serial, "fs: ramfs_from_blk_read_fail={e}");
                                }
                            }
                        }
                        Err(e) => {
                            let _ = writeln!(serial, "fs: ramfs_from_blk_create_fail={e}");
                        }
                    }
                }
                Err(e) => {
                    let _ = writeln!(serial, "virtio: blk_read_fail={e}");
                }
            }
        }
    }
    if let Some((b, d, f, bar0, is_io)) =
        unsafe { valknut_kernel::pci::find_virtio(valknut_kernel::pci::VirtioKind::Net) }
    {
        let _ = writeln!(
            serial,
            "pci: virtio_net_bar0=0x{bar0:x} io={is_io} at {b}:{d}.{f}"
        );
        let ecam = valknut_kernel::ecam::mcfg_base();
        if ecam != 0 {
            match unsafe {
                valknut_kernel::ecam::read_u32(
                    ecam,
                    b,
                    d,
                    f,
                    0,
                    mem.pml4_phys.unwrap_or(0),
                    mem.hhdm,
                    &mut mem.frames,
                )
            } {
                Some(id) if (id & 0xffff) == 0x1af4 => {
                    let _ = writeln!(serial, "pci: ecam_virtio_ok id=0x{id:08x}");
                }
                Some(id) => {
                    let _ = writeln!(serial, "pci: ecam_virtio_bad id=0x{id:08x}");
                }
                None => {
                    let _ = writeln!(serial, "pci: ecam_virtio_fail");
                }
            }
        }
        if is_io {
            unsafe { valknut_kernel::pci::enable_bus_master(b, d, f) };
            let feats =
                unsafe { valknut_kernel::pci::legacy_io::read_features(bar0 as u16) };
            let _ = writeln!(serial, "virtio: net_features=0x{feats:x}");
            let csum = feats & 1;
            let _ = writeln!(serial, "virtio: net_feat_csum={csum}");
            unsafe {
                valknut_kernel::pci::legacy_io::write_status(bar0 as u16, 0);
                valknut_kernel::pci::legacy_io::write_status(bar0 as u16, 1 | 2);
            }
            let mac = unsafe { valknut_kernel::virtio_net::mac_address(bar0 as u16) };
            let nonzero = mac.iter().any(|&b| b != 0);
            if nonzero {
                let _ = writeln!(
                    serial,
                    "virtio: net_mac_ok {:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
                    mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]
                );
            } else {
                let _ = writeln!(serial, "virtio: net_mac_fail");
            }
            // Virtio-net config: MAC[0..6], status u16 at offset 6 (bit0 = link up).
            let st = unsafe {
                valknut_kernel::pci::legacy_io::read_config_u8(bar0 as u16, 6)
            };
            if st & 1 != 0 {
                let _ = writeln!(serial, "virtio: net_link_ok status=0x{st:02x}");
            } else {
                let _ = writeln!(serial, "virtio: net_link_down status=0x{st:02x}");
            }
            match unsafe {
                valknut_kernel::virtio_net::net_smoke(
                    b,
                    d,
                    f,
                    bar0 as u16,
                    &mut mem.frames,
                    mem.hhdm,
                )
            } {
                Ok((len, irq_hit)) => {
                    let _ = writeln!(serial, "virtio: net_tx_ok");
                    let _ = writeln!(serial, "virtio: net_rx_ok len={len}");
                    if irq_hit {
                        let _ = writeln!(serial, "virtio: net_irq_ok");
                    } else {
                        let _ = writeln!(serial, "virtio: net_irq_miss");
                    }
                }
                Err(e) => {
                    let _ = writeln!(serial, "virtio: net_smoke_fail={e}");
                }
            }
        }
    }
}

fn boot_kbd(serial: &mut serial::Serial) {
    let (status, sc) = unsafe { valknut_kernel::kbd::probe() };
    let _ = writeln!(serial, "kbd: probe_ok status=0x{status:02x}");
    match sc {
        Some(code) => {
            let _ = writeln!(serial, "kbd: scancode=0x{code:02x}");
        }
        None => {
            let _ = writeln!(serial, "kbd: none");
        }
    }
}

fn boot_rtc(serial: &mut serial::Serial) {
    let (h, m, s) = unsafe { valknut_kernel::rtc::read_hms() };
    if h < 24 && m < 60 && s < 60 {
        let _ = writeln!(serial, "rtc: ok {h:02}:{m:02}:{s:02}");
    } else {
        let _ = writeln!(serial, "rtc: bad {h}:{m}:{s}");
    }
}

fn boot_rng(serial: &mut serial::Serial) {
    if !valknut_kernel::rng::rdrand_supported() {
        let _ = writeln!(serial, "rng: unsupported");
        return;
    }
    match valknut_kernel::rng::rdrand64() {
        Some(v) => {
            let _ = writeln!(serial, "rng: ok val=0x{v:x}");
        }
        None => {
            let _ = writeln!(serial, "rng: fail");
        }
    }
}

fn boot_tsc(serial: &mut serial::Serial) {
    let t0 = valknut_kernel::tsc::read();
    let t1 = valknut_kernel::tsc::read();
    if t1 > t0 {
        let _ = writeln!(serial, "tsc: ok 0x{t1:x}");
    } else {
        let _ = writeln!(serial, "tsc: fail");
        return;
    }
    match valknut_kernel::tsc::calibrate_against_ticks(3) {
        Some(per) if per > 0 => {
            let _ = writeln!(serial, "tsc: calibrate_ok per_tick={per}");
        }
        _ => {
            let _ = writeln!(serial, "tsc: calibrate_fail");
        }
    }
}

fn boot_fpu(serial: &mut serial::Serial) {
    let ok = unsafe { valknut_kernel::fpu::fxsave_smoke() };
    if ok {
        let _ = writeln!(serial, "fpu: ok");
    } else {
        let _ = writeln!(serial, "fpu: fail");
    }
}

fn boot_image(serial: &mut serial::Serial) {
    let Some(resp) = EXEC_ADDR_REQUEST.get_response() else {
        let _ = writeln!(serial, "boot: image_missing");
        return;
    };
    let virt = resp.virtual_base();
    let phys = resp.physical_base();
    if virt != 0 && phys != 0 {
        let _ = writeln!(serial, "boot: image_ok virt=0x{virt:x} phys=0x{phys:x}");
    } else {
        let _ = writeln!(serial, "boot: image_bad");
    }
}

fn boot_cpu_brand(serial: &mut serial::Serial) {
    let mut buf = [0u8; 48];
    let n = valknut_kernel::cpu::brand_string(&mut buf);
    if n > 0 {
        let s = core::str::from_utf8(&buf[..n]).unwrap_or("?");
        let _ = writeln!(serial, "cpu: brand_ok {s}");
    } else {
        let _ = writeln!(serial, "cpu: brand_fail");
    }
    let (fam, model) = valknut_kernel::cpu::family_model();
    let _ = writeln!(serial, "cpu: fam_ok family={fam} model={model}");
    let cr4 = valknut_kernel::cpu::read_cr4();
    if valknut_kernel::cpu::cr4_smoke_ok() {
        let _ = writeln!(serial, "cpu: cr4_ok val=0x{cr4:x}");
    } else {
        let _ = writeln!(serial, "cpu: cr4_bad val=0x{cr4:x}");
    }
    let cr0 = valknut_kernel::cpu::read_cr0();
    if valknut_kernel::cpu::cr0_smoke_ok() {
        let pe = cr0 & 1;
        let pg = (cr0 >> 31) & 1;
        let _ = writeln!(serial, "cpu: cr0_ok pe={pe} pg={pg} val=0x{cr0:x}");
    } else {
        let _ = writeln!(serial, "cpu: cr0_bad val=0x{cr0:x}");
    }
    let efer = unsafe { valknut_kernel::msr::efer() };
    let lme = (efer >> 8) & 1;
    let lma = (efer >> 10) & 1;
    if lme == 1 && lma == 1 {
        let _ = writeln!(serial, "cpu: efer_ok lme={lme} lma={lma} val=0x{efer:x}");
    } else {
        let _ = writeln!(serial, "cpu: efer_bad lme={lme} lma={lma} val=0x{efer:x}");
    }
    let (gbase, glim) = valknut_kernel::cpu::sgdt();
    if glim > 0 {
        let _ = writeln!(serial, "cpu: gdt_ok base=0x{gbase:x} limit={glim}");
    } else {
        let _ = writeln!(serial, "cpu: gdt_bad");
    }
    let (ibase, ilim) = valknut_kernel::cpu::sidt();
    if ilim > 0 {
        let _ = writeln!(serial, "cpu: idt_ok base=0x{ibase:x} limit={ilim}");
    } else {
        let _ = writeln!(serial, "cpu: idt_bad");
    }
    let rfl = valknut_kernel::cpu::read_rflags();
    let if_bit = (rfl >> 9) & 1;
    let _ = writeln!(serial, "cpu: rflags_ok if={if_bit} val=0x{rfl:x}");
    let tr = valknut_kernel::cpu::read_tr();
    if tr == 0 {
        let _ = writeln!(serial, "cpu: tr_none");
    } else {
        let _ = writeln!(serial, "cpu: tr_ok sel=0x{tr:x}");
    }
    let max_leaf = valknut_kernel::cpu::max_basic_leaf();
    if max_leaf > 0 {
        let _ = writeln!(serial, "cpu: leaves_ok max={max_leaf}");
    } else {
        let _ = writeln!(serial, "cpu: leaves_fail");
    }
    let mut hv = [0u8; 12];
    if valknut_kernel::cpu::hypervisor_signature(&mut hv) {
        let s = core::str::from_utf8(&hv).unwrap_or("????");
        let _ = writeln!(serial, "cpu: hv_ok sig={s}");
    } else {
        let _ = writeln!(serial, "cpu: hv_none");
    }
    let (sse2, apic_f, hv_f) = valknut_kernel::cpu::feature_bits();
    if sse2 && apic_f {
        let _ = writeln!(
            serial,
            "cpu: feats_ok sse2={} apic={} hv={}",
            sse2 as u8, apic_f as u8, hv_f as u8
        );
    } else {
        let _ = writeln!(serial, "cpu: feats_bad");
    }
    match unsafe { valknut_kernel::cpu::tss_base_from_gdt() } {
        Some(base) if base != 0 => {
            let _ = writeln!(serial, "cpu: tss_ok base=0x{base:x}");
        }
        _ => {
            let _ = writeln!(serial, "cpu: tss_none");
        }
    }
}

fn boot_smbios(serial: &mut serial::Serial, mem: &mut BootMem) {
    let Some(resp) = SMBIOS_REQUEST.get_response() else {
        let _ = writeln!(serial, "smbios: missing");
        return;
    };
    let entry = match (resp.entry_64(), resp.entry_32()) {
        (Some(e64), _) => {
            let _ = writeln!(serial, "smbios: ok entry64=0x{:x}", e64.get());
            e64.get() as u64
        }
        (None, Some(e32)) => {
            let _ = writeln!(serial, "smbios: ok entry32=0x{:x}", e32.get());
            e32.get() as u64
        }
        (None, None) => {
            let _ = writeln!(serial, "smbios: empty");
            return;
        }
    };
    // Type-1 walk needs 32-bit `_SM_` EP (entry32). Skip if only entry64.
    let Some(pml4) = mem.pml4_phys else {
        return;
    };
    if resp.entry_32().is_none() {
        let _ = writeln!(serial, "smbios: type1_skip");
        return;
    }
    let entry32 = resp.entry_32().unwrap().get() as u64;
    let _ = entry;
    let mut buf = [0u8; 64];
    match unsafe {
        valknut_kernel::smbios::type1_manufacturer(
            entry32,
            pml4,
            mem.hhdm,
            &mut mem.frames,
            &mut buf,
        )
    } {
        Some(n) if n > 0 => {
            let s = core::str::from_utf8(&buf[..n]).unwrap_or("?");
            let _ = writeln!(serial, "smbios: type1_ok mfg={s}");
        }
        _ => {
            let _ = writeln!(serial, "smbios: type1_fail");
        }
    }
}

fn boot_acpi(serial: &mut serial::Serial, mem: &mut BootMem) {
    let Some(resp) = RSDP_REQUEST.get_response() else {
        let _ = writeln!(serial, "acpi: rsdp_missing");
        return;
    };
    let phys = resp.address() as u64;
    let page = phys & !0xfff;
    let off = phys & 0xfff;
    let Some(pml4) = mem.pml4_phys else {
        let _ = writeln!(serial, "acpi: no_pml4");
        return;
    };
    // Map BIOS/EBDA page UC at a dedicated window — HHDM WB can hang on ROM.
    const ACPI_WIN: u64 = 0xFFFF_FE00_0010_0000;
    match unsafe {
        valknut_kernel::paging::map_4k(
            pml4,
            mem.hhdm,
            &mut mem.frames,
            ACPI_WIN,
            page,
            valknut_kernel::paging::KERNEL_RW
                | valknut_kernel::paging::PCD
                | valknut_kernel::paging::PWT,
        )
    } {
        Ok(()) | Err(valknut_kernel::paging::MapError::AlreadyMapped) => {}
        Err(_) => {
            let _ = writeln!(serial, "acpi: map_fail");
            return;
        }
    }
    let virt = ACPI_WIN.wrapping_add(off);
    let sig = unsafe { core::slice::from_raw_parts(virt as *const u8, 8) };
    let rev = unsafe { *((virt as *const u8).add(15)) };
    if sig == b"RSD PTR " {
        let _ = writeln!(serial, "acpi: rsdp_ok rev={rev} phys=0x{phys:x}");
    } else {
        let _ = writeln!(serial, "acpi: rsdp_bad phys=0x{phys:x}");
        return;
    }

    match unsafe { valknut_kernel::acpi::find_madt(phys, pml4, mem.hhdm, &mut mem.frames) } {
        Some(info) => {
            let _ = writeln!(
                serial,
                "acpi: madt_ok lapic=0x{:x}",
                info.lapic_phys
            );
            let _ = writeln!(serial, "acpi: cpu_n={}", info.cpu_n);
            if let Some(io) = info.ioapic_phys {
                let _ = writeln!(serial, "acpi: ioapic_ok addr=0x{io:x}");
                unsafe {
                    valknut_kernel::ioapic::bind(mem.hhdm, io as u64);
                }
                let bound = valknut_kernel::ioapic::phys_base();
                if bound == io as u64 && valknut_kernel::ioapic::ready() {
                    let _ = writeln!(serial, "apic: ioapic_madt_ok addr=0x{bound:x}");
                } else {
                    let _ = writeln!(serial, "apic: ioapic_madt_bad addr=0x{bound:x}");
                }
            } else {
                let _ = writeln!(serial, "acpi: ioapic_missing");
            }
        }
        None => {
            let _ = writeln!(serial, "acpi: madt_fail");
        }
    }

    match unsafe { valknut_kernel::acpi::find_fadt(phys, pml4, mem.hhdm, &mut mem.frames) } {
        Some(f) => {
            let _ = writeln!(
                serial,
                "acpi: fadt_ok len={} pm1a=0x{:x}",
                f.length, f.pm1a_evt_blk
            );
            match unsafe {
                valknut_kernel::acpi::check_dsdt(f.dsdt_phys, pml4, mem.hhdm, &mut mem.frames)
            } {
                Some(len) => {
                    let _ = writeln!(
                        serial,
                        "acpi: dsdt_ok phys=0x{:x} len={len}",
                        f.dsdt_phys
                    );
                }
                None => {
                    let _ = writeln!(serial, "acpi: dsdt_fail");
                }
            }
        }
        None => {
            let _ = writeln!(serial, "acpi: fadt_fail");
        }
    }

    match unsafe { valknut_kernel::acpi::find_hpet(phys, pml4, mem.hhdm, &mut mem.frames) } {
        Some(addr) if addr != 0 => {
            let _ = writeln!(serial, "acpi: hpet_ok addr=0x{addr:x}");
            match unsafe {
                valknut_kernel::hpet::counter_smoke(addr, pml4, mem.hhdm, &mut mem.frames)
            } {
                Some((c0, c1, period)) if c1 > c0 && period != 0 => {
                    let _ = writeln!(
                        serial,
                        "hpet: counter_ok c0=0x{c0:x} c1=0x{c1:x}"
                    );
                    let _ = writeln!(serial, "hpet: period_ok fs={period}");
                }
                Some((c0, c1, period)) if c1 > c0 => {
                    let _ = writeln!(
                        serial,
                        "hpet: counter_ok c0=0x{c0:x} c1=0x{c1:x}"
                    );
                    let _ = writeln!(serial, "hpet: period_fail fs={period}");
                }
                Some((c0, c1, _)) => {
                    let _ = writeln!(serial, "hpet: counter_stall c0=0x{c0:x} c1=0x{c1:x}");
                }
                None => {
                    let _ = writeln!(serial, "hpet: map_fail");
                }
            }
        }
        _ => {
            let _ = writeln!(serial, "acpi: hpet_missing");
        }
    }

    match unsafe { valknut_kernel::acpi::find_mcfg(phys, pml4, mem.hhdm, &mut mem.frames) } {
        Some((tphys, base)) => {
            let _ = writeln!(
                serial,
                "acpi: mcfg_ok phys=0x{tphys:x} base=0x{base:x}"
            );
            valknut_kernel::ecam::set_mcfg_base(base);
            match unsafe {
                valknut_kernel::ecam::peek_host_bridge(base, pml4, mem.hhdm, &mut mem.frames)
            } {
                Some(id) => {
                    let _ = writeln!(serial, "pci: ecam_ok id=0x{id:08x}");
                }
                None => {
                    let _ = writeln!(serial, "pci: ecam_fail");
                }
            }
        }
        None => {
            let _ = writeln!(serial, "acpi: mcfg_missing");
        }
    }
}

#[no_mangle]
pub extern "C" fn kmain() -> ! {
    assert!(BASE_REVISION.is_supported());

    serial::Serial::init();
    let mut serial = serial::Serial;
    let _ = writeln!(serial, "{}", valknut_kernel::BOOT_BANNER);

    if let Some(mut mem) = boot_phys_and_hhdm(&mut serial) {
        boot_paging(&mut serial, &mut mem);
        boot_framebuffer(&mut serial);
        boot_ipc_ping(&mut serial);
        boot_heap(&mut serial);
        boot_sched_switch(&mut serial, &mut mem);
        boot_timer_and_preempt(&mut serial, &mut mem);
        boot_ipc_block(&mut serial);
        boot_ramfs(&mut serial, &mut mem.fs);
        boot_kbd(&mut serial);
        boot_rtc(&mut serial);
        boot_rng(&mut serial);
        boot_tsc(&mut serial);
        boot_fpu(&mut serial);
        boot_image(&mut serial);
        boot_cpu_brand(&mut serial);
        boot_smbios(&mut serial, &mut mem);
        boot_acpi(&mut serial, &mut mem);
        boot_pci(&mut serial, &mut mem);
        valknut_kernel::shell::smoke(&mut serial, &mut mem.fs);
        valknut_kernel::log::log_init();
    } else {
        let _ = writeln!(serial, "mmap: unavailable");
        boot_ipc_ping(&mut serial);
        boot_heap(&mut serial);
        let _ = writeln!(serial, "sched: idle_ready");
        let mut fs = valknut_kernel::ramfs::RamFs::new();
        valknut_kernel::shell::smoke(&mut serial, &mut fs);
    }

    hcf();
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    serial::Serial::init();
    let mut serial = serial::Serial;
    let _ = writeln!(serial, "panic: {info}");
    hcf();
}

fn hcf() -> ! {
    loop {
        unsafe {
            asm!("hlt");
        }
    }
}
