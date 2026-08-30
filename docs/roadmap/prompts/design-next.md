# Design the next Valknut OS kernel step

You are Nemotron designing the **next smallest** step for Valknut OS (custom Rust + Limine). No Linux kernel.

## Already working (do not redo)

- Full boot smoke, virtio-blk R/W/flush/IRQ, nested ramfs + cd/cwd, shell suite + interactive session
- ACPI/HPET/ECAM/SMBIOS/CPU/TSC/FPU, MADT IOAPIC bind
- MBR sector-0 peek (`mbr: sig_ok`, `mbr: peek_ok`) — already verified green

## Goal

Pick ONE smallest next feature. Prefer: **serial log ring buffer** (capture N last lines in a wrap‑around buffer, display via a new `log` or `reboot` command) — not more CPUID dumps, not a second MBR dump.

## Output

1. Goal (one sentence)
2. Files under `os/kernel/src/` (list 2‑3)
3. Exact serial markers
4. Implementation sketch
5. Risks
6. Verification