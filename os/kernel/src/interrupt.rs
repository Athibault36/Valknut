//! Early interrupts: 8259 PIC + PIT IRQ0 (QEMU-friendly; LAPIC later).

use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

const PIC1_CMD: u16 = 0x20;
const PIC1_DATA: u16 = 0x21;
const PIC2_CMD: u16 = 0xA0;
const PIC2_DATA: u16 = 0xA1;
const PIT_CH0: u16 = 0x40;
const PIT_CMD: u16 = 0x43;

/// IRQ0 vector after remap.
pub const TIMER_VECTOR: u8 = 0x20;

static TICKS: AtomicU64 = AtomicU64::new(0);
static PREEMPT: AtomicBool = AtomicBool::new(false);
static VIRTIO_IRQ: AtomicBool = AtomicBool::new(false);

pub fn ticks() -> u64 {
    TICKS.load(Ordering::Relaxed)
}

pub fn take_preempt() -> bool {
    PREEMPT.swap(false, Ordering::SeqCst)
}

pub fn request_preempt() {
    PREEMPT.store(true, Ordering::SeqCst);
}

pub fn clear_virtio_irq() {
    VIRTIO_IRQ.store(false, Ordering::SeqCst);
}

pub fn take_virtio_irq() -> bool {
    VIRTIO_IRQ.swap(false, Ordering::SeqCst)
}

#[inline]
unsafe fn outb(port: u16, val: u8) {
    core::arch::asm!("out dx, al", in("dx") port, in("al") val, options(nostack, preserves_flags));
}

#[inline]
unsafe fn io_wait() {
    outb(0x80, 0);
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct IdtEntry {
    offset_low: u16,
    selector: u16,
    ist: u8,
    type_attr: u8,
    offset_mid: u16,
    offset_high: u32,
    zero: u32,
}

impl IdtEntry {
    const fn empty() -> Self {
        Self {
            offset_low: 0,
            selector: 0,
            ist: 0,
            type_attr: 0,
            offset_mid: 0,
            offset_high: 0,
            zero: 0,
        }
    }

#[cfg_attr(not(target_os = "none"), allow(dead_code))]
    fn set_handler(&mut self, handler: u64, selector: u16) {
        self.offset_low = handler as u16;
        self.offset_mid = (handler >> 16) as u16;
        self.offset_high = (handler >> 32) as u32;
        self.selector = selector;
        self.ist = 0;
        // Present, DPL0, 64-bit interrupt gate
        self.type_attr = 0x8E;
        self.zero = 0;
    }
}

#[repr(C, packed)]
struct IdtPointer {
    limit: u16,
    base: u64,
}

static mut IDT: [IdtEntry; 256] = [IdtEntry::empty(); 256];

#[cfg(target_os = "none")]
fn kernel_cs() -> u16 {
    let cs: u16;
    unsafe {
        core::arch::asm!("mov {:x}, cs", out(reg) cs, options(nomem, nostack, preserves_flags));
    }
    cs
}

/// Remap PIC IRQs to 0x20–0x2F and mask all except IRQ0.
pub unsafe fn init_pic() {
    outb(PIC1_CMD, 0x11);
    io_wait();
    outb(PIC2_CMD, 0x11);
    io_wait();
    outb(PIC1_DATA, 0x20);
    io_wait();
    outb(PIC2_DATA, 0x28);
    io_wait();
    outb(PIC1_DATA, 4);
    io_wait();
    outb(PIC2_DATA, 2);
    io_wait();
    outb(PIC1_DATA, 0x01);
    io_wait();
    outb(PIC2_DATA, 0x01);
    io_wait();
    // Unmask IRQ0 only on master; mask all slave.
    outb(PIC1_DATA, 0xFE);
    outb(PIC2_DATA, 0xFF);
}

/// Program PIT channel 0 to ~100 Hz (divisor 11932).
pub unsafe fn init_pit_100hz() {
    let divisor: u16 = 11932;
    outb(PIT_CMD, 0x36);
    outb(PIT_CH0, (divisor & 0xFF) as u8);
    outb(PIT_CH0, (divisor >> 8) as u8);
}

unsafe fn eoi_master() {
    outb(PIC1_CMD, 0x20);
}

#[allow(dead_code)]
unsafe fn eoi_slave() {
    outb(PIC2_CMD, 0x20);
    outb(PIC1_CMD, 0x20);
}

/// Unmask a PIC IRQ line (0–15), keeping other unmasked lines.
pub unsafe fn unmask_irq(irq: u8) {
    if irq < 8 {
        let mask = inb(PIC1_DATA) & !(1u8 << irq);
        outb(PIC1_DATA, mask);
    } else if irq < 16 {
        let mask = inb(PIC2_DATA) & !(1u8 << (irq - 8));
        outb(PIC2_DATA, mask);
        // Cascade IRQ2 must stay unmasked.
        let m1 = inb(PIC1_DATA) & !(1u8 << 2);
        outb(PIC1_DATA, m1);
    }
}

#[inline]
unsafe fn inb(port: u16) -> u8 {
    let val: u8;
    core::arch::asm!("in al, dx", in("dx") port, out("al") val, options(nostack, preserves_flags));
    val
}

/// Called from assembly stub after registers are saved enough for a C call.
#[no_mangle]
pub extern "C" fn timer_irq_handler() {
    TICKS.fetch_add(1, Ordering::Relaxed);
    request_preempt();
    unsafe {
        eoi_master();
    }
}

#[no_mangle]
pub extern "C" fn virtio_irq_handler() {
    VIRTIO_IRQ.store(true, Ordering::SeqCst);
    unsafe {
        crate::lapic::eoi();
    }
}

#[no_mangle]
pub extern "C" fn spurious_irq_handler() {
    // Soft-enabled LAPIC spurious; no EOI required for pure spurious.
}

#[cfg(target_os = "none")]
core::arch::global_asm!(
    ".global timer_irq_stub",
    "timer_irq_stub:",
    "push rax",
    "push rcx",
    "push rdx",
    "push rsi",
    "push rdi",
    "push r8",
    "push r9",
    "push r10",
    "push r11",
    "call timer_irq_handler",
    "pop r11",
    "pop r10",
    "pop r9",
    "pop r8",
    "pop rdi",
    "pop rsi",
    "pop rdx",
    "pop rcx",
    "pop rax",
    "iretq",
    ".global virtio_irq_stub",
    "virtio_irq_stub:",
    "push rax",
    "push rcx",
    "push rdx",
    "push rsi",
    "push rdi",
    "push r8",
    "push r9",
    "push r10",
    "push r11",
    "call virtio_irq_handler",
    "pop r11",
    "pop r10",
    "pop r9",
    "pop r8",
    "pop rdi",
    "pop rsi",
    "pop rdx",
    "pop rcx",
    "pop rax",
    "iretq",
    ".global spurious_irq_stub",
    "spurious_irq_stub:",
    "push rax",
    "call spurious_irq_handler",
    "pop rax",
    "iretq",
);

#[cfg(target_os = "none")]
unsafe extern "C" {
    fn timer_irq_stub();
    fn virtio_irq_stub();
    fn spurious_irq_stub();
}

/// Load IDT with timer gate at [`TIMER_VECTOR`].
pub unsafe fn init_idt() {
    #[cfg(target_os = "none")]
    {
        let cs = kernel_cs();
        IDT[TIMER_VECTOR as usize].set_handler(timer_irq_stub as usize as u64, cs);
        IDT[0xFF].set_handler(spurious_irq_stub as usize as u64, cs);
        IDT[crate::ioapic::VIRTIO_VECTOR as usize]
            .set_handler(virtio_irq_stub as usize as u64, cs);
    }
    let ptr = IdtPointer {
        limit: (core::mem::size_of_val(&*core::ptr::addr_of!(IDT)) - 1) as u16,
        base: core::ptr::addr_of!(IDT) as u64,
    };
    core::arch::asm!("lidt [{}]", in(reg) &ptr, options(readonly, nostack, preserves_flags));
}

/// Hook virtio completion to IOAPIC vector [`crate::ioapic::VIRTIO_VECTOR`].
pub unsafe fn enable_virtio_irq(irq_line: u8) {
    clear_virtio_irq();
    if !crate::ioapic::ready() || !crate::lapic::ready() {
        return;
    }
    #[cfg(target_os = "none")]
    {
        let cs = kernel_cs();
        let vector = crate::ioapic::VIRTIO_VECTOR as usize;
        IDT[vector].set_handler(virtio_irq_stub as usize as u64, cs);
        let ptr = IdtPointer {
            limit: (core::mem::size_of_val(&*core::ptr::addr_of!(IDT)) - 1) as u16,
            base: core::ptr::addr_of!(IDT) as u64,
        };
        core::arch::asm!("lidt [{}]", in(reg) &ptr, options(readonly, nostack, preserves_flags));
    }
    crate::ioapic::route_gsi(irq_line);
}

pub unsafe fn enable_interrupts() {
    core::arch::asm!("sti", options(nomem, nostack));
}

pub unsafe fn disable_interrupts() {
    core::arch::asm!("cli", options(nomem, nostack));
}

pub fn hlt() {
    unsafe {
        core::arch::asm!("hlt", options(nomem, nostack));
    }
}

/// Spin/`hlt` until at least `n` timer ticks have been observed (interrupts must be on).
pub fn wait_ticks(n: u64) {
    let start = ticks();
    while ticks().wrapping_sub(start) < n {
        hlt();
    }
}

/// Full early timer bring-up: PIC + PIT + IDT + STI.
pub unsafe fn init_timer() {
    disable_interrupts();
    init_pic();
    init_pit_100hz();
    init_idt();
    enable_interrupts();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idt_entry_size() {
        assert_eq!(core::mem::size_of::<IdtEntry>(), 16);
    }

    #[test]
    fn preempt_flag_roundtrip() {
        request_preempt();
        assert!(take_preempt());
        assert!(!take_preempt());
    }
}
