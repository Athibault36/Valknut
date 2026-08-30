# Valknut — Custom Microkernel Operating System

**Valknut** is a custom bare-metal Rust microkernel operating system built from the ground up, without any Linux kernel dependency. The project demonstrates independent OS development with modern tooling, focused on executable loading, hardware bring-up, and a comprehensive shell interface.

| Property | Value |
|---|---|
| **Type** | Custom microkernel OS (x86_64) |
| **Language** | Rust (no_std, freestanding) |
| **Boot Loader** | Limine v10.x |
| **Virtualization** | QEMU with KVM acceleration |
| **Build System** | CMake + Ninja + cargo |
| **Budget** | ~$200 OSS-first |
| **Horizon** | 12 months (Q1 2026 active) |
| **Brand** | Norse valknut motif — see `docs/brand/IDENTITY.md` |

## Products

This monorepo contains two related but distinct products:

### Valknut OS (`os/`)
Custom bare-metal Rust microkernel → bootable ISO (**not** Linux).
- Custom Rust kernel with Limine boot
- Hardware initialization (ACPI, HPET, ECAM, virtio devices)
- In-kernel ramfs filesystem
- Comprehensive serial shell with 30+ built-in commands
- ELF and PE/COFF binary loaders
- Interactive shell session verification

### Valknut Forge (`forge/`)
Builder agent system on the dev host (Windows + Core Ultra + NIM).
- Agent framework for OS construction
- NIM model integration (Lightning/Ultra)
- Multi-agent workflows (Hermes primary, OpenHands/MCP secondary)
- CMake/Rust/Go toolchain orchestration

## Quick Start

```bash
# Open in Cursor
code c:\dev\Valknut

# Read the active milestone
# docs/roadmap/CURRENT.md

# Advance the current milestone
# Ask the agent: "advance the current Valknut milestone"
```

## Project Status — Q1 2026 Pivot

**Phase:** Windows program execution support

### ✅ Completed (Rolling)

| Milestone | Description |
|---|---|
| Microkernel bring-up | Serial/FB output, ACPI/HPET/ECAM/virtio, MADT IOAPIC, ramfs, shell suite |
| ELF binary loader | Magic `\x7fELF` validation, entry point extraction in `os/kernel/src/lib.rs` |
| PE/COFF (Windows EXE) loader | MZ→PE signature validation, PE32/PE32+ entry point extraction |
| `exec` shell command | Full integration in `os/kernel/src/shell.rs` with dispatch to builtins and externals |
| Full smoke green | All core QEMU smoke tests passing with new `exec` command capability |

### 🔄 Active Goal

Extend Windows program execution support (POSIX-like API, process spawning, dynamic linking) — keep going, no pause.

## Technical Highlights

### Hardware Bring-Up

- **Serial console** — COM1 polled output with branded banner
- **Framebuffer** — Norse knot pattern, steel/ember color scheme per `docs/brand/IDENTITY.md`
- **ACPI parsing** — RSDP → RSDT → MADT/FADT with IOAPIC binding from MADT tables
- **HPET counter** — MMIO smoke test validated
- **PCI enumeration** — ECAM config space probing; virtio-blk, virtio-net, legacy devices
- **MSR/RDRAND** — CPUID brand string, timestamp counter, hardware random number
- **SSE/FXSAVE** — Floating-point context support
- **BSS heap allocator** — Early memory management
- **IPC capability-based** — Sync endpoint ping between subsystems

### Filesystem & Shell

- **ramfs** — In-kernel fixed-capacity RAM filesystem with:
  - `mkdir`, `cd`, `chdir` (with `.`, `..` support)
  - `ls`, `pwd`, `rm`, `create`, `read`
  - Nested directory creation
  - Automatic parent directory creation
- **Shell** — 30+ built-in commands with line editor
  - `help`, `exit`, `true`, `false`, `test`, `cd`, `pwd`, `mkdir`, `echo`, `rm`
  - `log`, `cap`, `sysinfo`, `clear`, `mem`, `pci`, `ticks`, `apic`, `cr4`, `cr0`
  - `efer`, `gdt`, `idt`, `leaves`, `hv` (register diagnostics)
  - `exec` command for program execution
  - `which` command (regression fixed)
  - Interactive session with feed-based smoke testing

### Binary Execution

- **ELF loader** — `\x7fELF` magic validation, entry point extraction
- **PE/COFF loader** — MZ→PE signature validation for both PE32 and PE32+ formats
- **`exec` command** — Shell command to execute programs: `exec <prog> [args...]`
- **QEMU verification** — Smoke tests pass for exec command integration

### Verification Results

All core smoke tests pass when booted in QEMU via `powershell -File forge/tools/qemu-boot.ps1`:

```
✅ Serial banner (Valknut boot OK)
✅ Limine memory map
✅ Physical frame allocation
✅ HHDM probe
✅ IPC ping
✅ BSS heap operations
✅ ramfs operations (create, read, mkdir, chdir, rm)
✅ MBR sector 0 peek
✅ IOAPIC MADT binding
✅ Shell interactive session
✅ Shell cd/cwd
✅ Shell ls ramfs
✅ Nested mkdir operations
✅ exec command integration
✅ which command (regression fixed)
```

Run verification:

```bash
powershell -File forge/tools/qemu-boot.ps1
```

## Repository Layout

```
valknut/
├── forge/                    # Builder agent system (host)
│   ├── agents/               # Hermes config, role prompts
│   ├── sandbox/              # Docker/Firecracker recipes
│   ├── tools/                # CMake wrappers, CI helpers
│   └── README.md
├── os/                       # Custom OS (built by Forge)
│   ├── boot/                 # Limine config + ISO build
│   ├── kernel/               # Rust microkernel crate
│   │   ├── lib.rs            # ELF/PE loaders, exec dispatcher
│   │   ├── shell.rs          # Shell with 30+ built-ins
│   │   ├── ramfs.rs          # In-kernel RAM filesystem
│   │   ├── ioapic.rs         # I/O APIC management
│   │   ├── log.rs            # Serial log ring buffer
│   │   └── kmain.rs          # Kernel entry point
│   ├── drivers/              # Net, FB, NPU HAL (later)
│   ├── userland/             # init, shell, services (later)
│   └── docs/                 # Architecture specs (Q1)
├── docs/roadmap/             # CURRENT.md, MASTER_PLAN.md
├── forge/.env.example        # NIM credentials template
└── README.md                 # This file
```

## Roadmap

| Phase | Focus |
|---|---|
| **Q1 2026** | Windows program execution support (current) — ELF/PE loaders, exec command, binary verification |
| Q2 2026 | Core services — FS, networking, drivers via parallel agent roles; branded shell chrome |
| Q3 2026 | Harden — Security, package manager, deeper tests/fuzz seeds |
| Q4 2026 | Release — Long-context integration passes; bootable ISO beta; Ultra sparingly for architecture passes |

View current milestone: [`docs/roadmap/CURRENT.md`](docs/roadmap/CURRENT.md)

## GitHub Grant Justification

This project deserves grant support because:

1. **Innovation** — Custom microkernel OS from scratch, rare in the Rust ecosystem without Linux dependency
2. **Educational Value** — Demonstrates OS fundamentals (boot, ACPI, interruptfs, filesystems, binary loading) without Linux complexity
3. **Practical Windows Execution** — PE/COFF loader and `exec` command bridge the gap between research OS and practical program running
4. **Quality Assurance** — Comprehensive QEMU smoke test suite ensures reliability; all core subsystems verified
5. **Budget Efficiency** — Free/OSS approach; no DGX or paid cluster required; ~$200 budget intact
6. **Sustainable Roadmap** — 12-month plan with measurable milestones; clear Q1/Q2/Q3/Q4 progression
7. **Modern Tooling** — Demonstrates best practices: no_std Rust, Limine boot, CMake/Ninja, QEMU verification, agent-assisted development

## Budget Map (~$200 intact)

| Spend | Amount |
|---|---|
| USB / blank media for real-metal boots | small slice of $200 |
| Domain/docs hosting (optional) | small slice or free |
| Toolchains, QEMU, Docker, Limine, Rust/Go | **$0** OSS |
| NIM Ultra | **free tier / credits first**; paid only if explicitly topped up — not assumed |
| Concurrent agents | throttled so API cost stays near zero |

**Hard rule:** Prefer $0 burn; never require DGX or paid clusters.

## License

MIT — see [LICENSE](LICENSE).

## Contact & Support

- **Repository:** `c:\dev\Valknut` (local path; not OneDrive)
- **Active milestone:** [`docs/roadmap/CURRENT.md`](docs/roadmap/CURRENT.md)
- **Ask the agent:** *"advance the current Valknut milestone"*
- **Bug reports / feature requests:** Open an issue in the repository

---

*Last updated: August 29, 2026 — Q1 pivot phase in progress, Windows program execution support active*