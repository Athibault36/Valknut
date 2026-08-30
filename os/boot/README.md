# Boot (Limine)

Limine config for **Valknut OS** (custom Rust kernel — no Linux in the chain).

## Layout

| Path | Purpose |
|------|---------|
| `limine.conf` | Boot menu + Limine protocol entry |
| `../kernel/` | Freestanding kernel ELF (`valknut-kernel`) |
| `build/` | ISO output (gitignored locally via `*.iso`) |

## Build & run

From repo root (Docker sandbox — QEMU/xorriso live there):

```powershell
powershell -File forge/tools/qemu-boot.ps1
```

Or on Linux / inside the sandbox:

```bash
bash forge/tools/qemu-boot.sh
```

Expect serial output containing `Valknut boot OK`.

## Notes

- Host stub (`cargo test` / `check-kernel-stub`) stays available without Limine.
- Freestanding binary: `cargo build -p valknut-kernel --release --target x86_64-unknown-none --features boot --bin valknut-kernel`
