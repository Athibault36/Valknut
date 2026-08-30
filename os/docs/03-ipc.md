# Capability IPC

**Status:** Q1 — sync multi-slot endpoints + cap table; blocking recv timeout; no userland yet.

## Model

Valknut uses **capability-based** IPC: a task may only invoke objects it holds caps for. No ambient authority for filesystem or network.

## Objects (provisional)

| Object | Purpose |
|--------|---------|
| Task | Scheduling identity |
| Memory | Mapped region / page grant |
| Endpoint | Synchronous or queued messages |
| Interrupt | IRQ → notification (later) |
| Device | MMIO / DMA window (later) |

## What works today

| Marker | Behavior |
|--------|----------|
| `ipc: ping_ok=` | Cap table install + lookup roundtrip |
| `ipc: queue_ok` | Multi-slot FIFO (`n=… caps=…`) |
| `ipc: block_timeout_ok` | Blocking recv wakes/times out on ticks |

## Sync RPC (first IPC style)

1. Client sends message + optional caps to an endpoint.
2. Server receives, handles, replies.
3. Kernel copies small payloads (copy-in/copy-out).

Async notifications (IRQs, completion) come after sync RPC hardens.

## Isolation rules

- Caps are unforgeable kernel tokens; transfer only via explicit grant/delegate.
- Driver tasks do not share the kernel address space.
- Forge Docker networking is unrelated — OS net is virtio smoke → later userland.

## Next

- Cross-task endpoints without boot-only globals.
- Interrupt caps tied to IOAPIC vectors.
