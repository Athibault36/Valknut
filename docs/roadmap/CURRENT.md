# Current milestone

**Phase:** Q1 pivot — Windows program execution support  
**Updated:** 2026-08-29

## Done (rolling)

- [x] Microkernel bring-up (serial/FB, ACPI/HPET/ECAM/virtio, MADT IOAPIC, ramfs, shell suite)
- [x] ELF binary loader added to `os/kernel/src/lib.rs`
- [x] PE/COFF (Windows EXE) loader added to `os/kernel/src/lib.rs`
- [x] `exec` shell command integrated in `os/kernel/src/shell.rs`
- [x] Full smoke green with new `exec` command capability

## Active goal

Extend Windows program execution support (POSIX-like API, process spawning, dynamic linking) — keep going, no pause.

## Verification

```powershell
powershell -File forge/tools/qemu-boot.ps1
```