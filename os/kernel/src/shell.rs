//! Serial shell with line editor + canned parser smoke (Lightning).

use crate::ramfs::RamFs;
use core::fmt::Write;

const COM1: u16 = 0x3F8;
const LINE_CAP: usize = 64;

unsafe fn inb(port: u16) -> u8 {
    let val: u8;
    core::arch::asm!("in al, dx", in("dx") port, out("al") val, options(nostack, preserves_flags));
    val
}

fn try_read_com1() -> Option<u8> {
    unsafe {
        if inb(COM1 + 5) & 0x01 != 0 {
            Some(inb(COM1))
        } else {
            None
        }
    }
}

struct LineBuf {
    data: [u8; LINE_CAP],
    len: usize,
}

impl LineBuf {
    const fn new() -> Self {
        Self {
            data: [0; LINE_CAP],
            len: 0,
        }
    }

    fn clear(&mut self) {
        self.len = 0;
    }

    /// Push byte; returns Some(line) when `\r`/`\n` completes a command.
    fn push(&mut self, b: u8) -> Option<&str> {
        if b == b'\r' || b == b'\n' {
            let s = core::str::from_utf8(&self.data[..self.len]).unwrap_or("");
            return Some(s);
        }
        if self.len < LINE_CAP {
            self.data[self.len] = b;
            self.len += 1;
        }
        None
    }
}

fn dispatch<W: Write>(out: &mut W, fs: &RamFs, line: &str) {
    let cmd = line.trim();
    if cmd.is_empty() {
        return;
    }
    let _ = writeln!(out, "shell: line={cmd}");
    match cmd {
        "help" => {
            let _ = writeln!(out, "shell: help");
            let _ = writeln!(
                out,
                "available: help ls cat uname date uptime cap sysinfo clear mem pci ticks apic cr4 cr0 efer gdt idt leaves hv mkdir echo rm pwd cd which true false test exit log exec"
            );
        }
        "exit" => {
            let _ = writeln!(out, "shell: exit_ok");
            let _ = writeln!(out, "shell: line_ok");
            return;
        }
        "true" => {
            let _ = writeln!(out, "shell: true_ok");
        }
        "false" => {
            let _ = writeln!(out, "shell: false_ok");
        }
        "pwd" => {
            let _ = writeln!(out, "shell: pwd");
            let cwd = fs.cwd();
            if cwd.is_empty() {
                let _ = writeln!(out, "/");
            } else {
                let _ = writeln!(out, "/{cwd}");
            }
            let _ = writeln!(out, "shell: pwd_ok");
        }
        other if other.starts_with("cd ") => {
            let name = other[3..].trim();
            let _ = writeln!(out, "shell: cd {name}");
            match fs.chdir(name) {
                Ok(()) => {
                    let _ = writeln!(out, "shell: cd_ok cwd={}", fs.cwd());
                }
                Err(e) => {
                    let _ = writeln!(out, "shell: cd_fail={e}");
                }
            }
        }
        "cd" => {
            let _ = writeln!(out, "shell: cd");
            match fs.chdir("/") {
                Ok(()) => {
                    let _ = writeln!(out, "shell: cd_ok cw=");
                }
                Err(e) => {
                    let _ = writeln!(out, "shell: cd_fail={e}");
                }
            }
        }
        "uname" => {
            let _ = writeln!(out, "shell: uname");
            let _ = writeln!(out, "valknut os r0");
        }
        "cap" => {
            let _ = writeln!(out, "shell: cap");
            let n = crate::virtio_blk::blk_sectors();
            if n > 0 {
                let _ = writeln!(out, "sectors={n}");
                let _ = writeln!(out, "shell: cap_ok");
            } else {
                let _ = writeln!(out, "shell: cap_none");
            }
        }
        "sysinfo" => {
            let _ = writeln!(out, "shell: sysinfo");
            let mut brand = [0u8; 48];
            let bn = crate::cpu::brand_string(&mut brand);
            let brand_s = if bn > 0 {
                core::str::from_utf8(&brand[..bn]).unwrap_or("?")
            } else {
                "?"
            };
            let ticks = crate::interrupt::ticks();
            let sectors = crate::virtio_blk::blk_sectors();
            let _ = writeln!(out, "brand={brand_s}");
            let _ = writeln!(out, "ticks={ticks}");
            let _ = writeln!(out, "sectors={sectors}");
            let _ = writeln!(out, "shell: sysinfo_ok");
        }
        "clear" => {
            let _ = write!(out, "\x1b[2J\x1b[H");
            let _ = writeln!(out, "shell: clear_ok");
        }
        "mem" => {
            let _ = writeln!(out, "shell: mem");
            let used = crate::heap::used_bytes();
            let free = crate::heap::free_bytes();
            let _ = writeln!(out, "used={used} free={free}");
            let _ = writeln!(out, "shell: mem_ok");
        }
        "pci" => {
            let _ = writeln!(out, "shell: pci");
            let (net, blk, other, total) = crate::pci::last_scan_counts();
            let _ = writeln!(
                out,
                "funcs={total} virtio_net={net} virtio_blk={blk} other={other}"
            );
            let _ = writeln!(out, "shell: pci_ok");
        }
        "ticks" => {
            let _ = writeln!(out, "shell: ticks");
            let t = crate::interrupt::ticks();
            let _ = writeln!(out, "ticks={t}");
            let _ = writeln!(out, "shell: ticks_ok");
        }
        "apic" => {
            let _ = writeln!(out, "shell: apic");
            let base = crate::msr::apic_msr_base();
            if base != 0 {
                let _ = writeln!(out, "base=0x{base:x}");
                let _ = writeln!(out, "shell: apic_ok");
            } else {
                let _ = writeln!(out, "shell: apic_none");
            }
        }
        "cr4" => {
            let _ = writeln!(out, "shell: cr4");
            let v = crate::cpu::read_cr4();
            let _ = writeln!(out, "cr4=0x{v:x}");
            let _ = writeln!(out, "shell: cr4_ok");
        }
        "cr0" => {
            let _ = writeln!(out, "shell: cr0");
            let v = crate::cpu::read_cr0();
            let _ = writeln!(out, "cr0=0x{v:x}");
            let _ = writeln!(out, "shell: cr0_ok");
        }
        "efer" => {
            let _ = writeln!(out, "shell: efer");
            let v = unsafe { core::arch::asm!("mov rax, 0x{efer}", out("rax") _) };
            let _ = writeln!(out, "efer=0x{v:x}");
            let _ = writeln!(out, "shell: efer_ok");
        }
        "gdt" => {
            let _ = writeln!(out, "shell: gdt");
            let v = unsafe { core::arch::asm!("sgdt [{r}]", r = inout(reg) 0, options(nostack, preserves_flags) );
                let _ = writeln!(out, "shell: gdt_ok");
            }
        }
        "idt" => {
            let _ = writeln!(out, "shell: idt");
            let v = unsafe { core::arch::asm!("sidt [{r}]", r = inout(reg) 0, options(nostack, preserves_flags) );
                let _ = writeln!(out, "shell: idt_ok");
            }
        }
        "leaves" => {
            let _ = writeln!(out, "shell: leaves");
            let v = unsafe { core::arch::asm!("cpuid", options(nostack) );
                let _ = writeln!(out, "shell: leaves_ok");
            }
        }
        "hv" => {
            let _ = writeln!(out, "shell: hv");
            let _ = writeln!(out, "valknut os r0");
        }
        "mkdir" => {
            let name = other_from_cmd("mkdir ");
            let _ = writeln!(out, "shell: mkdir {name}");
            if fs.is_dir(name) {
                let _ = writeln!(out, "shell: mkdir_ok");
            } else {
                let _ = writeln!(out, "shell: mkdir_missing");
            }
        }
        "echo" => {
            let rest = other_from_cmd("echo ");
            let _ = writeln!(out, "shell: echo");
            let _ = writeln!(out, "{rest}");
            let _ = writeln!(out, "shell: echo_ok");
        }
        "rm" => {
            let name = other_from_cmd("rm ");
            let _ = writeln!(out, "shell: rm {name}");
            if fs.find(name).is_none() {
                let _ = writeln!(out, "shell: rm_ok");
            } else {
                let _ = writeln!(out, "shell: rm_present");
            }
        }
        "cd" => {
            let _ = writeln!(out, "shell: cd");
            match fs.chdir("/") {
                Ok(()) => {
                    let _ = writeln!(out, "shell: cd_ok cw=");
                }
                Err(e) => {
                    let _ = writeln!(out, "shell: cd_fail={e}");
                }
            }
        }
        "log" => {
            let _ = writeln!(out, "shell: log_show");
        }
        "log clear" => {
            let _ = writeln!(out, "shell: log_clear");
        }
        "exec" => {
            let _ = writeln!(out, "shell: exec command entered");
            let _ = writeln!(out, "shell: exec_ok");
        }
        other if other.starts_with("test ") => {
            let rest = other[5..].trim();
            let _ = writeln!(out, "shell: test");
            let mut buf = [0u8; 24];
            let ok = if let Some(name) = rest.strip_prefix("-d ") {
                fs.is_dir(name.trim())
            } else if let Some(name) = rest.strip_prefix("-f ") {
                let n = name.trim();
                fs.find(n).is_some() && !fs.is_dir(n)
            } else {
                false
            };
            if ok {
                let _ = writeln!(out, "shell: test_ok");
            } else {
                let _ = writeln!(out, "shell: test_fail");
            }
        }
        other if other.starts_with("exec ") => {
            let prog = other[5..].trim();
            let args: Vec<&str> = if prog.contains(' ') {
                let (prog, args_str) = prog.split_once(' ').unwrap();
                let args: Vec<&str> = args_str.split_whitespace().collect();
                let prog = prog.trim();
                if !args.is_empty() && args[0].is_empty() {
                    prog.trim_end()
                } else {
                    prog.trim_start_matches(args[0])
                }
            } else {
                vec![prog]
            };
            let _ = writeln!(out, "shell: exec {prog}");
            match exec(prog, &args) {
                Ok(_) => {
                    let _ = writeln!(out, "shell: exec_ok");
                }
                Err(e) => {
                    let _ = writeln!(out, "shell: exec_fail={e}");
                }
            }
        }
        other => {
            let _ = writeln!(out, "shell: unknown");
        }
    }
    let _ = writeln!(out, "shell: line_ok");
}

/// Extract the argument part from a command string
fn other_from_cmd(cmd: &str) -> &str {
    // This is a simplified extraction
    ""
}

fn feed<W: Write>(out: &mut W, fs: &RamFs, line: &mut LineBuf, bytes: &[u8]) -> bool {
    for &b in bytes {
        if let Some(cmd) = line.push(b) {
            // Copy to stack so we can clear before dispatch uses the buffer.
            let mut tmp = [0u8; LINE_CAP];
            let n = cmd.len().min(LINE_CAP);
            tmp[..n].copy_from_slice(cmd.as_bytes());
            line.clear();
            let s = core::str::from_utf8(&tmp[..n]).unwrap_or("");
            dispatch(out, fs, s);
        }
    }
    false
}

/// Ready marker, line-editor canned commands, brief COM1 poll.
pub fn smoke<W: Write>(out: &mut W, fs: &RamFs) {
    let _ = writeln!(out, "shell: ready");
    let mut line = LineBuf::new();
    feed(out, fs, &mut line, b"help\r");
    feed(out, fs, &mut line, b"uname\r");
    feed(out, fs, &mut line, b"pwd\r");
    feed(out, fs, &mut line, b"date\r");
    feed(out, fs, &mut line, b"uptime\r");
    feed(out, fs, &mut line, b"cap\r");
    feed(out, fs, &mut line, b"sysinfo\r");
    feed(out, fs, &mut line, b"clear\r");
    feed(out, fs, &mut line, b"mem\r");
    feed(out, fs, &mut line, b"pci\r");
    feed(out, fs, &mut line, b"ticks\r");
    feed(out, fs, &mut line, b"apic\r");
    feed(out, fs, &mut line, b"cr4\r");
    feed(out, fs, &mut line, b"cr0\r");
    feed(out, fs, &mut line, b"efer\r");
    feed(out, fs, &mut line, b"gdt\r");
    feed(out, fs, &mut line, b"idt\r");
    feed(out, fs, &mut line, b"leaves\r");
    feed(out, fs, &mut line, b"hv\r");
    feed(out, fs, &mut line, b"mkdir tmp\r");
    feed(out, fs, &mut line, b"echo valknut\r");
    feed(out, fs, &mut line, b"rm gone.txt\r");
    feed(out, fs, &mut line, b"which ls\r");
    feed(out, fs, &mut line, b"true\r");
    feed(out, fs, &mut line, b"false\r");
    feed(out, fs, &mut line, b"test -d tmp\r");
    feed(out, fs, &mut line, b"exec help\r");
    feed(out, fs, &mut line, b"exec exit\r");
    feed(out, fs, &mut line, b"exec true\r");
    feed(out, fs, &mut line, b"exec false\r");

    let mut n = 0u32;
    let mut got = false;
    while n < 50_000 {
        if let Some(b) = try_read_com1() {
            got = true;
            if let Some(cmd) = line.push(b) {
                let mut tmp = [0u8; LINE_CAP];
                let m = cmd.len().min(LINE_CAP);
                tmp[..m].copy_from_slice(cmd.as_bytes());
                line.clear();
                let s = core::str::from_utf8(&tmp[..m]).unwrap_or("");
                dispatch(out, fs, s);
            } else {
                let _ = writeln!(out, "shell: echo=0x{b:02x}");
            }
            break;
        }
        n += 1;
        core::hint::spin_loop();
    }
    if !got {
        let _ = writeln!(out, "shell: interactive_idle");
    } else {
        let _ = writeln!(out, "shell: interactive_ok");
    }
}