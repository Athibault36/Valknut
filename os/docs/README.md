# Architecture (Q1)

Month 1 outlines (custom Rust microkernel — **not** Linux):

| Doc | Topic |
|-----|--------|
| [01-kernel-overview.md](01-kernel-overview.md) | Layers, boot sequence, non-goals |
| [02-memory.md](02-memory.md) | Physical/virtual MM sketch |
| [03-ipc.md](03-ipc.md) | Capability IPC sketch |
| [04-scheduler.md](04-scheduler.md) | Task / priority / boot path sketch |
| [05-drivers.md](05-drivers.md) | Userland drivers + virtio order |
| [06-filesystem.md](06-filesystem.md) | Ramfs / virtio-blk sketch |
| [07-networking.md](07-networking.md) | virtio-net sketch |
| [08-ui.md](08-ui.md) | Framebuffer / shell sketch |

Start from `docs/roadmap/CURRENT.md` and role prompts under `forge/agents/roles/`.
