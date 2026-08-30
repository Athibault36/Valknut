# Driver model

**Status:** Q1 — early in-kernel smokes; userland drivers still the long-term model.

## Principles

- Prefer **userland driver tasks** with Device / Interrupt / Memory caps (see `03-ipc.md`).
- In-kernel only for earliest bring-up (serial, PIT, virtio smoke, ACPI tables).
- No Linux driver ABI; virtio + PCI are first-class QEMU targets.

## What works in QEMU today

| Driver / table | Markers |
|----------------|---------|
| COM1 serial | boot banner + shell |
| PS/2 i8042 | `kbd: probe_ok` |
| CMOS RTC | `rtc: ok` |
| PIT + LAPIC/IOAPIC | `timer: ticks`, `apic: lapic=1 ioapic=1` |
| Framebuffer | `fb: brand_fill_ok`, `knot_ok`, `text_ok` |
| PCI BAR dump | `pci: bars_ok` |
| Virtio-blk (legacy IO) | `blk_cap_ok`, `blk_read_ok`, `blk_write_ok`, `blk_irq_ok` |
| Virtio-net (legacy IO) | `net_mac_ok`, `net_link_ok`, `net_tx_ok`, `net_rx_ok`, `net_irq_ok` |
| ACPI | `rsdp_ok`, `madt_ok`, `fadt_ok`, `dsdt_ok`, `hpet_ok` |
| SMBIOS | `smbios: ok`, `type1_ok` |

## Layers (target)

| Layer | Responsibility |
|-------|----------------|
| Bus probe | PCI / virtio discovery |
| Driver task | Owns MMIO/DMA windows via caps |
| IRQ path | Interrupt cap → endpoint notify |
| Policy | Integration / security roles decide grants |

## Isolation

- Drivers do not map arbitrary physical RAM; only granted frames.
- DMA buffers allocated by kernel/MM and handed as Memory caps.
- Forge host tools (Docker, NIM) never appear in the OS driver stack.

## Next

- Move virtio paths toward interrupt-driven queues without full boot-time smoke reset.
- HPET clocksource (table address known: `acpi: hpet_ok`).
- Userland driver tasks once IPC + map caps harden.
