# Memory manager

**Status:** Q1 — own CR3 + 4KiB map; HHDM retained; UC windows for firmware/MMIO.

## Principles

- Kernel owns physical frames; userland gets mapped regions via caps (see `03-ipc.md`).
- Higher-half kernel link (`0xffffffff80000000`); Limine HHDM kept after CR3 handoff.
- No demand-paging in Q1; explicit `map_4k` only.

## Physical memory

1. Limine `MemoryMapRequest` — done.
2. Usable bump prefers ≥ 1 MiB — done (`phys.rs`).
3. Contiguous frame alloc for virtio queues — done.
4. HHDM probe write/read — done.

## Virtual memory

| Region | Use |
|--------|-----|
| Higher-half kernel | Code, rodata, BSS, early heap |
| HHDM (`0xffff8000_0000_0000` typical) | Phys↔virt for RAM |
| Smoke virt `0xfffffe00_0000_0000` | Own `map_4k` leaf |
| UC windows `0xfffffe00_0010_0000+` | ACPI/RSDP, SMBIOS, HPET (PCD\|PWT) |

**Own CR3:** `adopt_limine_pml4` clones PML4 (`paging: own_cr3=`).

**Own map:** `map_4k` walks/allocates PDPT/PD/PT (`paging: map_ok`).

**Note:** BIOS/ROM via WB HHDM can hang — ACPI/SMBIOS/HPET use dedicated UC maps.

## Early heap

BSS bump + LIFO free-list (`heap.rs`, 64 KiB). Markers: `bump_ok`, `free_ok`, `stats_ok`.

## Image bases

Limine `ExecutableAddressRequest` → `boot: image_ok virt=… phys=…`.
