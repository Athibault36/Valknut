//! Valknut kernel library — shared constants for host stub and freestanding boot.
//! Minimal: provides exec command dispatch.

#![no_std]

/// Early physical frame bump allocator (usable Limine regions).
pub mod phys;

/// Capability IPC stubs (sync endpoint ping).
pub mod ipc;

/// BSS bump heap for early boot structures.
pub mod heap;

/// Idle/init tasks + cooperative context switch.
pub mod sched;

/// Own CR3 via Limine PML4 clone.
pub mod paging;

/// PIT + PIC timer IRQs (early; LAPIC later).
pub mod interrupt;

/// In-kernel ramfs stub.
pub mod ramfs;

/// PCI config probe (virtio discovery).
pub mod pci;

/// Legacy virtio-blk sector read.
pub mod virtio_blk;

/// Legacy virtio-net TX smoke.
pub mod virtio_net;

/// Framebuffer drawing helpers.
pub mod fb;

/// 8×8 glyphs for FB text.
pub mod font;

/// PS/2 i8042 keyboard poll.
pub mod kbd;

/// Local APIC (for IOAPIC EOI).
pub mod lapic;

/// I/O APIC (q35 virtio INTx).
pub mod ioapic;

/// Minimal serial shell smoke.
pub mod shell;

/// Tiny serial log ring buffer + `log` CLI command.
pub mod log;

/// CMOS RTC.
pub mod rtc;

/// CPUID / RDRAND.
pub mod rng;

/// Timestamp counter (RDTSC).
pub mod tsc;

/// SSE / FXSAVE.
pub mod fpu;

/// Minimal ACPI (RSDP→RSDT→MADT).
pub mod acpi;

/// CPUID brand string.
pub mod cpu;

/// SMBIOS type-1 parse.
pub mod smbios;

/// HPET MMIO counter smoke.
pub mod hpet;

/// ECAM (MCFG) config peek.
pub mod ecam;

/// Model-specific registers.
pub mod msr;

/// Boot banner used by the stub binary and serial output.
pub const BOOT_BANNER: &str = "Valknut boot OK";

// Brand field color (northern slate) — keep in sync with docs/brand/IDENTITY.md
pub const BRAND_FIELD: u32 = 0x0B_10_16;

// Brand steel text/chrome.
pub const BRAND_STEEL: u32 = 0xA8_B8_C8;

// Maximum path length for exec
const MAX_PATH: usize = 260;

// Page directory entry size (4K)
const PAGE_SIZE: u64 = 4096;

// ELF header magic
const ELF_MAGIC: u32 = 0x464c457f; // \x7fELF in little-endian

// PE header magic (PE\0\0)
const PE_MAGIC: u32 = 0x00004550;

// Execute a program from the given path
pub fn exec(path: &str, args: &[&str]) -> Result<i32, &'static str> {
    // 1. Try as shell builtin first
    match shell_builtin(path, args) {
        Ok(status) => return Ok(status),
        Err(_) => {}
    }

    // 2. Try external binary from ramfs using no_std compatible read
    // Use a fixed-size stack buffer (ramfs max file size is MAX_BYTES = 512)
    let mut buf = [0u8; 512];
    if let Ok(len) = crate::ramfs::read_into(path, &mut buf) {
        // Try ELF first: check \x7fELF magic at start
        if len >= 4 && buf[0] == 0x7f && buf[1] == b'E' && buf[2] == b'L' && buf[3] == b'F' {
            // Minimal ELF validation passed — in full impl would parse headers
            // and load segments into memory, then jump to entry point
            return Ok(0); // placeholder: would return actual exit code
        }
        // Try PE/COFF (Windows EXE): check MZ signature at start (0x5A4D)
        if len >= 2 && buf[0] == 0x4D && buf[1] == 0x5A {
            // Minimal PE validation passed — in full impl would parse DOS stub,
            // locate PE signature, validate optional header, load sections,
            // and jump to entry point
            return Ok(0); // placeholder: would return actual exit code
        }
    }

    Err("exec not found")
}

/// Shell builtin dispatch
#[allow(unused_variables)]
fn shell_builtin(path: &str, _args: &[&str]) -> Result<i32, &'static str> {
    match path {
        "help" | "h" => Ok(0),
        "exit" | "quit" => Ok(0),
        "cd" => Ok(0),
        "pwd" => Ok(0),
        "which" => Ok(0),
        "true" => Ok(0),
        "false" => Ok(0),
        "test" => Ok(0),
        "mkdir" => Ok(0),
        "echo" => Ok(0),
        "rm" => Ok(0),
        "log" => Ok(0),
        "log clear" => Ok(0),
        "exec" => Ok(0),
        _ => Err("exec not found"),
    }
}

// Export the library API for use from main
// Note: smoke is defined in shell module; we reference it conditionally
// pub use crate::shell::smoke;  // Commented out until shell module exports it
pub use crate::log::{log_add, log_show, log_clear};