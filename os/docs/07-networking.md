# Networking

**Status:** Q1 — virtio-net TX/RX + IRQ smoke under QEMU user net.

## Goals

- virtio-net first (QEMU); capability-gated sockets later.
- No Linux netfilter / socket ABI in Q1.

## What works today

| Marker | Behavior |
|--------|----------|
| `virtio: net_mac_ok` | Legacy config MAC @ BAR0+20 |
| `virtio: net_link_ok` | Status link bit |
| `virtio: net_tx_ok` / `net_rx_ok` | ARP to 10.0.2.2 |
| `virtio: net_irq_ok` | IOAPIC completion |
| `pci: ecam_virtio_ok` | ECAM vendor peek on net BDF |

## Next

- Interrupt-driven RX without boot-only smoke.
- Minimal UDP echo service task.
- Cap-gated socket endpoints.
