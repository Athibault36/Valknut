# Filesystem

**Status:** Q1 — in-kernel ramfs smoke; virtio-blk sector seed; dir/rm.

## Goals

- Capability-addressed storage (open via caps, not ambient paths in drivers).
- Ramfs for bring-up; virtio-blk backend seeding files.
- No Linux VFS ABI.

## What works today

| Marker | Behavior |
|--------|----------|
| `fs: ramfs_ok` | create/read `ok.txt` |
| `fs: dir_ok` | `mkdir` directory entries |
| `fs: rm_ok` | remove by name |
| `virtio: blk_read_ok` / `blk_write_ok` / `blk_flush_*` | Sector R/W + optional flush |
| `fs: ramfs_from_blk_ok` | Sector-0 magic → ramfs `blk0` |
| Shell `ls` / `cat` / `mkdir` / `rm` / `pwd` | Lists dirs with `/` suffix |

## Layout (provisional)

| Layer | Role |
|-------|------|
| Ramfs | In-kernel name→bytes (+ `is_dir`) |
| Block | virtio-blk (legacy IO BAR) |
| Later | Nested dirs + FS-server tasks via caps |

## Next

- Nested path walk.
- Persist ramfs image on blk.
- Userland FS server.
