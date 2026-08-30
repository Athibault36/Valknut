# Kernel overview

**Status:** Q1 continuous — custom Rust microkernel (Limine), **not** Linux.  
**Boot:** Limine → freestanding `os/kernel` → serial + framebuffer smoke.

## Goals (Q1)

- Boot on QEMU (real-metal ISO later).
- Privilege boundary: kernel vs future userland.
- MM, capability IPC, cooperative sched, early drivers.
- Forge (NIM/Hermes/Docker) stays on the **host** — never inside the kernel.

## What boots today (QEMU smoke)

| Area | Greppable markers |
|------|-------------------|
| Boot / image | `Valknut boot OK`, `boot: image_ok` |
| Memory | mmap, phys, HHDM, own CR3, `paging: map_ok` |
| Heap | `heap: bump_ok`, `free_ok`, `stats_ok` |
| Sched / IRQ | coop switch, PIT ticks, soft preempt, LAPIC/IOAPIC |
| IPC | ping, multi-slot queue, blocking timeout |
| FB / brand | fill, knot, glyph text |
| ACPI | `rsdp_ok`, `madt_ok`, `cpu_n`, `ioapic_ok`, `fadt_ok` |
| SMBIOS | `smbios: ok`, `type1_ok` |
| Time | RTC, RDTSC, `tsc: calibrate_ok` |
| CPU | RDRAND, SSE/FXSAVE, CPUID brand |
| Virtio-blk | features, capacity, R/W, IRQ → ramfs `blk0` |
| Virtio-net | MAC, link, TX/RX, IRQ |
| Shell | help/ls/cat/uname/date/uptime/cap |

## Layers

| Layer | Responsibility | See |
|-------|----------------|-----|
| Boot | Limine ELF + requests | this doc |
| Memory | Phys bump, HHDM, paging | `02-memory.md` |
| IPC / caps | Capability tables + queues | `03-ipc.md` |
| Scheduler | Coop + soft preempt | `04-scheduler.md` |
| Drivers | virtio / serial / FB / PS/2 | `05-drivers.md` |
| FS | ramfs (+ blk seed) | `06-filesystem.md` |
| Net | virtio-net smoke | `07-networking.md` |
| UI | FB brand + serial shell | `08-ui.md` |

## Non-goals (still)

- No Linux ABI / modules.
- No full userland / package manager.
- No Dear ImGui shell yet (brand tokens in docs + FB).

## Boot sequence

1. Firmware / QEMU → Limine (BIOS ISO).
2. Limine satisfies mmap/HHDM/FB/RSDP/SMBIOS/exec-address requests.
3. `kmain` runs ordered smokes, then serial shell canned feed, then HLT.

## Brand

FB uses `docs/brand/IDENTITY.md` (`BRAND_FIELD` `#0B1016`, steel/ember).
