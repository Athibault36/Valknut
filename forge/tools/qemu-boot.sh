#!/usr/bin/env bash
# Build freestanding kernel, pack Limine ISO, boot QEMU; require serial banner.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
KERNEL_DIR="$ROOT/os/kernel"
BOOT_DIR="$ROOT/os/boot"
OUT_DIR="$ROOT/os/boot/build"
LIMINE_DIR="$OUT_DIR/limine"
ISO="$OUT_DIR/valknut-x86_64.iso"
SERIAL_LOG="$OUT_DIR/qemu-serial.log"

mkdir -p "$OUT_DIR"

echo "==> Building freestanding kernel"
cd "$KERNEL_DIR"
RUSTFLAGS="-C relocation-model=static" \
  cargo build --release --target x86_64-unknown-none --features boot --bin valknut-kernel
KERNEL_ELF="$KERNEL_DIR/target/x86_64-unknown-none/release/valknut-kernel"

echo "==> Fetching Limine binaries (v10.x-binary)"
if [[ ! -x "$LIMINE_DIR/limine" ]]; then
  rm -rf "$LIMINE_DIR"
  git clone https://github.com/limine-bootloader/limine.git --branch=v10.x-binary --depth=1 "$LIMINE_DIR"
  make -C "$LIMINE_DIR"
fi

echo "==> Assembling ISO (Limine only — no Linux kernel)"
ISO_ROOT="$OUT_DIR/iso_root"
rm -rf "$ISO_ROOT"
mkdir -p "$ISO_ROOT/boot/limine" "$ISO_ROOT/EFI/BOOT"
cp -v "$KERNEL_ELF" "$ISO_ROOT/boot/kernel"
cp -v "$BOOT_DIR/limine.conf" "$ISO_ROOT/boot/limine/"
cp -v "$LIMINE_DIR/limine-bios.sys" "$LIMINE_DIR/limine-bios-cd.bin" \
      "$LIMINE_DIR/limine-uefi-cd.bin" "$ISO_ROOT/boot/limine/"
cp -v "$LIMINE_DIR/BOOTX64.EFI" "$ISO_ROOT/EFI/BOOT/"
cp -v "$LIMINE_DIR/BOOTIA32.EFI" "$ISO_ROOT/EFI/BOOT/"

xorriso -as mkisofs -R -r -J \
  -b boot/limine/limine-bios-cd.bin \
  -no-emul-boot -boot-load-size 4 -boot-info-table \
  --efi-boot boot/limine/limine-uefi-cd.bin \
  -efi-boot-part --efi-boot-image --protective-msdos-label \
  "$ISO_ROOT" -o "$ISO"
"$LIMINE_DIR/limine" bios-install "$ISO"

echo "==> QEMU (serial -> $SERIAL_LOG)"
rm -f "$SERIAL_LOG"
VDISK="$OUT_DIR/vdisk.img"
dd if=/dev/zero of="$VDISK" bs=1M count=8 status=none
printf 'ValknutBlk' | dd of="$VDISK" bs=1 conv=notrunc status=none
printf 'SectorOne!' | dd of="$VDISK" bs=1 seek=512 conv=notrunc status=none
printf '\x55\xAA' | dd of="$VDISK" bs=1 seek=510 conv=notrunc status=none
timeout 60 qemu-system-x86_64 \
  -M q35 \
  -cpu max \
  -m 512M \
  -cdrom "$ISO" \
  -boot d \
  -serial file:"$SERIAL_LOG" \
  -display none \
  -device ramfb \
  -device virtio-net-pci,netdev=n0,disable-modern=on \
  -netdev user,id=n0 \
  -drive if=none,id=vd0,format=raw,file="$VDISK" \
  -device virtio-blk-pci,drive=vd0,disable-modern=on \
  -no-reboot \
  || true

echo "==> Serial log:"
cat "$SERIAL_LOG" || true

pass=0
if grep -q "Valknut boot OK" "$SERIAL_LOG"; then
  echo "PASS: serial banner found"
  pass=1
else
  echo "FAIL: serial banner not found"
fi

if grep -q "mmap: usable=" "$SERIAL_LOG"; then
  echo "PASS: Limine memory map summary found"
else
  echo "FAIL: memory map summary not found"
  pass=0
fi

if grep -q "phys: smoke_frame=0x" "$SERIAL_LOG"; then
  echo "PASS: physical frame smoke alloc found"
else
  echo "FAIL: physical frame smoke alloc not found"
  pass=0
fi

if grep -q "hhdm: probe virt=0x" "$SERIAL_LOG"; then
  echo "PASS: HHDM smoke probe found"
else
  echo "FAIL: HHDM smoke probe not found"
  pass=0
fi

if grep -q "ipc: ping_ok=" "$SERIAL_LOG"; then
  echo "PASS: IPC ping smoke found"
else
  echo "FAIL: IPC ping smoke not found"
  pass=0
fi

if grep -q "heap: bump_ok" "$SERIAL_LOG"; then
  echo "PASS: BSS heap bump found"
else
  echo "FAIL: BSS heap bump not found"
  pass=0
fi

if grep -q "heap: free_ok" "$SERIAL_LOG"; then
  echo "PASS: heap free-list reuse"
else
  echo "FAIL: heap free-list reuse missing"
  pass=0
fi

if grep -q "heap: stats_ok" "$SERIAL_LOG"; then
  echo "PASS: heap used/free stats"
else
  echo "FAIL: heap stats missing"
  pass=0
fi

if grep -q "sched: idle_ready" "$SERIAL_LOG"; then
  echo "PASS: scheduler idle stub found"
else
  echo "FAIL: scheduler idle stub not found"
  pass=0
fi

if grep -q "paging:.*own_cr3=0x" "$SERIAL_LOG"; then
  echo "PASS: own CR3 / PML4 adopt found"
else
  echo "FAIL: own CR3 / PML4 adopt not found"
  pass=0
fi

if grep -q "paging: map_ok virt=0x" "$SERIAL_LOG"; then
  echo "PASS: own 4KiB page map found"
else
  echo "FAIL: own 4KiB page map not found"
  pass=0
fi

if grep -q "sched: switch_ok" "$SERIAL_LOG"; then
  echo "PASS: cooperative context switch found"
else
  echo "FAIL: cooperative context switch not found"
  pass=0
fi

if grep -q "ipc: queue_ok" "$SERIAL_LOG"; then
  echo "PASS: multi-slot IPC queue found"
else
  echo "FAIL: multi-slot IPC queue not found"
  pass=0
fi

if grep -q "timer: ticks=" "$SERIAL_LOG"; then
  echo "PASS: PIT timer ticks found"
else
  echo "FAIL: PIT timer ticks not found"
  pass=0
fi

if grep -q "sched: preempt_ok" "$SERIAL_LOG"; then
  echo "PASS: soft preempt on tick found"
else
  echo "FAIL: soft preempt on tick not found"
  pass=0
fi

if grep -q "ipc: block_timeout_ok" "$SERIAL_LOG"; then
  echo "PASS: blocking recv timeout found"
else
  echo "FAIL: blocking recv timeout not found"
  pass=0
fi

if grep -q "fs: ramfs_ok" "$SERIAL_LOG"; then
  echo "PASS: ramfs smoke found"
else
  echo "FAIL: ramfs smoke not found"
  pass=0
fi

if grep -q "fs: dir_ok" "$SERIAL_LOG"; then
  echo "PASS: ramfs directory"
else
  echo "FAIL: ramfs directory missing"
  pass=0
fi

if grep -q "fs: nested_ok" "$SERIAL_LOG"; then
  echo "PASS: ramfs nested mkdir"
else
  echo "FAIL: ramfs nested mkdir missing"
  pass=0
fi

if grep -q "fs: cwd_ok" "$SERIAL_LOG"; then
  echo "PASS: ramfs cwd/chdir"
else
  echo "FAIL: ramfs cwd/chdir missing"
  pass=0
fi

if grep -q "fs: rm_ok" "$SERIAL_LOG"; then
  echo "PASS: ramfs remove"
else
  echo "FAIL: ramfs remove missing"
  pass=0
fi

if grep -q "fs: write_ok" "$SERIAL_LOG"; then
  echo "PASS: ramfs write"
else
  echo "FAIL: ramfs write missing"
  pass=0
fi

if grep -qE "fb: brand_fill_ok|fb: unavailable|fb: none|fb: skip_fill" "$SERIAL_LOG"; then
  echo "PASS: framebuffer path reported"
else
  echo "FAIL: framebuffer path missing"
  pass=0
fi

# Prefer brand fill when a usable FB exists.
if grep -q "fb: brand_fill_ok" "$SERIAL_LOG"; then
  echo "PASS: brand framebuffer fill found"
fi

if grep -q "fb: knot_ok" "$SERIAL_LOG"; then
  echo "PASS: valknut knot draw found"
else
  echo "FAIL: valknut knot draw not found"
  pass=0
fi

if grep -q "fb: text_ok" "$SERIAL_LOG"; then
  echo "PASS: framebuffer glyph text found"
else
  echo "FAIL: framebuffer glyph text missing"
  pass=0
fi

if grep -q "pci: virtio_net_ok" "$SERIAL_LOG"; then
  echo "PASS: virtio-net PCI probe found"
else
  echo "FAIL: virtio-net PCI probe not found"
  pass=0
fi

if grep -q "pci: virtio_blk_ok" "$SERIAL_LOG"; then
  echo "PASS: virtio-blk PCI probe found"
else
  echo "FAIL: virtio-blk PCI probe not found"
  pass=0
fi

if grep -q "pci: bars_ok" "$SERIAL_LOG"; then
  echo "PASS: PCI BAR dump"
else
  echo "FAIL: PCI BAR dump missing"
  pass=0
fi

if grep -q "virtio: blk_features=0x" "$SERIAL_LOG"; then
  echo "PASS: virtio-blk legacy features read"
else
  echo "FAIL: virtio-blk legacy features missing"
  pass=0
fi

if grep -q "virtio: blk_feat_flush=" "$SERIAL_LOG"; then
  echo "PASS: virtio-blk flush feature bit"
else
  echo "FAIL: virtio-blk flush feature bit missing"
  pass=0
fi

if grep -q "virtio: blk_cap_ok" "$SERIAL_LOG"; then
  echo "PASS: virtio-blk capacity config"
else
  echo "FAIL: virtio-blk capacity missing"
  pass=0
fi

if grep -q "virtio: blk_read_ok" "$SERIAL_LOG"; then
  echo "PASS: virtio-blk sector 0 read"
else
  echo "FAIL: virtio-blk sector 0 read missing"
  pass=0
fi

if grep -q "virtio: blk_read2_ok" "$SERIAL_LOG"; then
  echo "PASS: virtio-blk two-sector read"
else
  echo "FAIL: virtio-blk two-sector read missing"
  pass=0
fi

if grep -q "virtio: blk_irq_ok" "$SERIAL_LOG"; then
  echo "PASS: virtio-blk PIC IRQ completion"
elif grep -q "virtio: blk_irq_miss" "$SERIAL_LOG"; then
  echo "PASS: virtio-blk IRQ deferred (poll completion ok)"
else
  echo "FAIL: virtio-blk IRQ status missing"
  pass=0
fi

if grep -q "mbr: peek_ok" "$SERIAL_LOG" && grep -q "mbr: sig_ok" "$SERIAL_LOG"; then
  echo "PASS: MBR sector0 peek"
else
  echo "FAIL: MBR sector0 peek missing"
  pass=0
fi

if grep -q "virtio: blk_write_ok" "$SERIAL_LOG"; then
  echo "PASS: virtio-blk write+readback"
else
  echo "FAIL: virtio-blk write smoke missing"
  pass=0
fi

if grep -qE "virtio: blk_flush_(ok|skip)" "$SERIAL_LOG"; then
  echo "PASS: virtio-blk flush"
else
  echo "FAIL: virtio-blk flush missing"
  pass=0
fi

if grep -q "apic: lapic=1" "$SERIAL_LOG"; then
  echo "PASS: LAPIC/IOAPIC init"
else
  echo "FAIL: LAPIC/IOAPIC init missing"
  pass=0
fi

if grep -q "apic: msr_ok" "$SERIAL_LOG"; then
  echo "PASS: IA32_APIC_BASE MSR"
else
  echo "FAIL: IA32_APIC_BASE MSR missing"
  pass=0
fi

if grep -q "fs: ramfs_from_blk_ok" "$SERIAL_LOG"; then
  echo "PASS: ramfs seeded from virtio-blk"
else
  echo "FAIL: ramfs-from-blk missing"
  pass=0
fi

if grep -q "virtio: net_tx_ok" "$SERIAL_LOG"; then
  echo "PASS: virtio-net TX smoke"
else
  echo "FAIL: virtio-net TX smoke missing"
  pass=0
fi

if grep -q "virtio: net_features=0x" "$SERIAL_LOG"; then
  echo "PASS: virtio-net features"
else
  echo "FAIL: virtio-net features missing"
  pass=0
fi

if grep -q "virtio: net_feat_csum=" "$SERIAL_LOG"; then
  echo "PASS: virtio-net CSUM feature bit"
else
  echo "FAIL: virtio-net CSUM feature bit missing"
  pass=0
fi

if grep -q "virtio: net_mac_ok" "$SERIAL_LOG"; then
  echo "PASS: virtio-net MAC config"
else
  echo "FAIL: virtio-net MAC missing"
  pass=0
fi

if grep -q "virtio: net_link_ok" "$SERIAL_LOG"; then
  echo "PASS: virtio-net link status"
else
  echo "FAIL: virtio-net link missing"
  pass=0
fi

if grep -q "virtio: net_rx_ok" "$SERIAL_LOG"; then
  echo "PASS: virtio-net RX smoke"
else
  echo "FAIL: virtio-net RX smoke missing"
  pass=0
fi

if grep -q "virtio: net_irq_ok" "$SERIAL_LOG"; then
  echo "PASS: virtio-net IOAPIC IRQ"
elif grep -q "virtio: net_irq_miss" "$SERIAL_LOG"; then
  echo "PASS: virtio-net IRQ deferred (poll ok)"
else
  echo "FAIL: virtio-net IRQ status missing"
  pass=0
fi

if grep -q "kbd: probe_ok" "$SERIAL_LOG"; then
  echo "PASS: PS/2 i8042 probe"
else
  echo "FAIL: PS/2 i8042 probe missing"
  pass=0
fi

if grep -q "rtc: ok" "$SERIAL_LOG"; then
  echo "PASS: CMOS RTC read"
else
  echo "FAIL: CMOS RTC missing"
  pass=0
fi

if grep -q "rng: ok" "$SERIAL_LOG"; then
  echo "PASS: RDRAND smoke"
elif grep -q "rng: unsupported" "$SERIAL_LOG"; then
  echo "PASS: RDRAND unsupported (reported)"
else
  echo "FAIL: RDRAND status missing"
  pass=0
fi

if grep -q "tsc: ok" "$SERIAL_LOG"; then
  echo "PASS: RDTSC smoke"
else
  echo "FAIL: RDTSC missing"
  pass=0
fi

if grep -q "tsc: calibrate_ok" "$SERIAL_LOG"; then
  echo "PASS: TSC vs PIT calibrate"
else
  echo "FAIL: TSC calibrate missing"
  pass=0
fi

if grep -q "fpu: ok" "$SERIAL_LOG"; then
  echo "PASS: SSE/FXSAVE smoke"
else
  echo "FAIL: SSE/FXSAVE missing"
  pass=0
fi

if grep -q "boot: image_ok" "$SERIAL_LOG"; then
  echo "PASS: executable image address"
else
  echo "FAIL: executable image address missing"
  pass=0
fi

if grep -q "cpu: brand_ok" "$SERIAL_LOG"; then
  echo "PASS: CPUID brand string"
else
  echo "FAIL: CPUID brand missing"
  pass=0
fi

if grep -q "cpu: fam_ok" "$SERIAL_LOG"; then
  echo "PASS: CPUID family/model"
else
  echo "FAIL: CPUID family/model missing"
  pass=0
fi

if grep -q "cpu: cr4_ok" "$SERIAL_LOG"; then
  echo "PASS: CR4 PAE/OSFXSR"
else
  echo "FAIL: CR4 smoke missing"
  pass=0
fi

if grep -q "cpu: cr0_ok" "$SERIAL_LOG"; then
  echo "PASS: CR0 PE/PG"
else
  echo "FAIL: CR0 smoke missing"
  pass=0
fi

if grep -q "cpu: efer_ok" "$SERIAL_LOG"; then
  echo "PASS: IA32_EFER LME/LMA"
else
  echo "FAIL: IA32_EFER missing"
  pass=0
fi

if grep -q "cpu: gdt_ok" "$SERIAL_LOG"; then
  echo "PASS: SGDT"
else
  echo "FAIL: SGDT missing"
  pass=0
fi

if grep -q "cpu: idt_ok" "$SERIAL_LOG"; then
  echo "PASS: SIDT"
else
  echo "FAIL: SIDT missing"
  pass=0
fi

if grep -q "cpu: rflags_ok" "$SERIAL_LOG"; then
  echo "PASS: RFLAGS"
else
  echo "FAIL: RFLAGS missing"
  pass=0
fi

if grep -qE "cpu: tr_(ok|none)" "$SERIAL_LOG"; then
  echo "PASS: STR task register"
else
  echo "FAIL: STR missing"
  pass=0
fi

if grep -q "cpu: leaves_ok" "$SERIAL_LOG"; then
  echo "PASS: CPUID max leaf"
else
  echo "FAIL: CPUID max leaf missing"
  pass=0
fi

if grep -qE "cpu: hv_(ok|none)" "$SERIAL_LOG"; then
  echo "PASS: CPUID hypervisor leaf"
else
  echo "FAIL: CPUID hypervisor missing"
  pass=0
fi

if grep -q "cpu: feats_ok" "$SERIAL_LOG"; then
  echo "PASS: CPUID feature bits"
else
  echo "FAIL: CPUID features missing"
  pass=0
fi

if grep -qE "cpu: tss_(ok|none)" "$SERIAL_LOG"; then
  echo "PASS: TSS base decode"
else
  echo "FAIL: TSS decode missing"
  pass=0
fi

if grep -q "smbios: ok" "$SERIAL_LOG"; then
  echo "PASS: SMBIOS via Limine"
else
  echo "FAIL: SMBIOS missing"
  pass=0
fi

if grep -q "smbios: type1_ok" "$SERIAL_LOG"; then
  echo "PASS: SMBIOS type-1 manufacturer"
else
  echo "FAIL: SMBIOS type-1 missing"
  pass=0
fi

if grep -q "acpi: rsdp_ok" "$SERIAL_LOG"; then
  echo "PASS: ACPI RSDP via Limine"
else
  echo "FAIL: ACPI RSDP missing"
  pass=0
fi

if grep -q "acpi: madt_ok" "$SERIAL_LOG"; then
  echo "PASS: ACPI MADT via RSDT"
else
  echo "FAIL: ACPI MADT missing"
  pass=0
fi

if grep -qE "acpi: cpu_n=[1-9]" "$SERIAL_LOG"; then
  echo "PASS: MADT local-APIC count"
else
  echo "FAIL: MADT cpu_n missing"
  pass=0
fi

if grep -q "acpi: ioapic_ok" "$SERIAL_LOG"; then
  echo "PASS: MADT IOAPIC entry"
else
  echo "FAIL: MADT IOAPIC missing"
  pass=0
fi

if grep -q "apic: ioapic_madt_ok" "$SERIAL_LOG"; then
  echo "PASS: IOAPIC bound from MADT"
else
  echo "FAIL: IOAPIC MADT bind missing"
  pass=0
fi

if grep -q "acpi: fadt_ok" "$SERIAL_LOG"; then
  echo "PASS: ACPI FADT via RSDT"
else
  echo "FAIL: ACPI FADT missing"
  pass=0
fi

if grep -q "acpi: dsdt_ok" "$SERIAL_LOG"; then
  echo "PASS: ACPI DSDT via FADT"
else
  echo "FAIL: ACPI DSDT missing"
  pass=0
fi

if grep -q "acpi: hpet_ok" "$SERIAL_LOG"; then
  echo "PASS: ACPI HPET via RSDT"
else
  echo "FAIL: ACPI HPET missing"
  pass=0
fi

if grep -q "hpet: counter_ok" "$SERIAL_LOG"; then
  echo "PASS: HPET main counter"
else
  echo "FAIL: HPET counter missing"
  pass=0
fi

if grep -q "hpet: period_ok" "$SERIAL_LOG"; then
  echo "PASS: HPET clock period"
else
  echo "FAIL: HPET period missing"
  pass=0
fi

if grep -qE "acpi: mcfg_(ok|missing)" "$SERIAL_LOG"; then
  echo "PASS: ACPI MCFG probe"
else
  echo "FAIL: ACPI MCFG status missing"
  pass=0
fi

if grep -q "pci: ecam_ok" "$SERIAL_LOG"; then
  echo "PASS: ECAM host-bridge peek"
else
  echo "FAIL: ECAM peek missing"
  pass=0
fi

if grep -q "pci: ecam_virtio_ok" "$SERIAL_LOG"; then
  echo "PASS: ECAM virtio-net peek"
else
  echo "FAIL: ECAM virtio-net missing"
  pass=0
fi

if grep -q "pci: ecam_blk_ok" "$SERIAL_LOG"; then
  echo "PASS: ECAM virtio-blk peek"
else
  echo "FAIL: ECAM virtio-blk missing"
  pass=0
fi

if grep -q "shell: ready" "$SERIAL_LOG"; then
  echo "PASS: serial shell ready"
else
  echo "FAIL: serial shell ready missing"
  pass=0
fi

if grep -q "valknut os r0" "$SERIAL_LOG"; then
  echo "PASS: shell uname"
else
  echo "FAIL: shell uname missing"
  pass=0
fi

if grep -q "shell: pwd_ok" "$SERIAL_LOG"; then
  echo "PASS: shell pwd"
else
  echo "FAIL: shell pwd missing"
  pass=0
fi

if grep -q "shell: cd_ok cwd=a/b" "$SERIAL_LOG" && grep -q "/a/b" "$SERIAL_LOG"; then
  echo "PASS: shell cd/cwd"
else
  echo "FAIL: shell cd/cwd missing"
  pass=0
fi

if grep -q "shell: ls" "$SERIAL_LOG" && grep -q "ok.txt" "$SERIAL_LOG" && grep -q "blk0" "$SERIAL_LOG"; then
  echo "PASS: shell ls ramfs"
else
  echo "FAIL: shell ls ramfs missing"
  pass=0
fi

if grep -q "tmp/" "$SERIAL_LOG" && grep -q "shell: mkdir_ok" "$SERIAL_LOG"; then
  echo "PASS: shell mkdir/dir"
else
  echo "FAIL: shell mkdir/dir missing"
  pass=0
fi

if grep -q "nest/x/" "$SERIAL_LOG" && grep -q "shell: mkdir nest/x" "$SERIAL_LOG"; then
  echo "PASS: shell nested mkdir"
else
  echo "FAIL: shell nested mkdir missing"
  pass=0
fi

if grep -q "shell: echo_ok" "$SERIAL_LOG"; then
  echo "PASS: shell echo"
else
  echo "FAIL: shell echo missing"
  pass=0
fi

if grep -q "shell: rm_ok" "$SERIAL_LOG"; then
  echo "PASS: shell rm"
else
  echo "FAIL: shell rm missing"
  pass=0
fi

if grep -q "shell: which_ok" "$SERIAL_LOG"; then
  echo "PASS: shell which"
else
  echo "FAIL: shell which missing"
  pass=0
fi

if grep -q "shell: true_ok" "$SERIAL_LOG"; then
  echo "PASS: shell true"
else
  echo "FAIL: shell true missing"
  pass=0
fi

if grep -q "shell: false_ok" "$SERIAL_LOG"; then
  echo "PASS: shell false"
else
  echo "FAIL: shell false missing"
  pass=0
fi

if grep -q "shell: test_ok" "$SERIAL_LOG"; then
  echo "PASS: shell test"
else
  echo "FAIL: shell test missing"
  pass=0
fi

if grep -q "shell: cat_ok" "$SERIAL_LOG"; then
  echo "PASS: shell cat"
else
  echo "FAIL: shell cat missing"
  pass=0
fi

if grep -q "shell: date_ok" "$SERIAL_LOG"; then
  echo "PASS: shell date"
else
  echo "FAIL: shell date missing"
  pass=0
fi

if grep -q "shell: uptime_ok" "$SERIAL_LOG"; then
  echo "PASS: shell uptime"
else
  echo "FAIL: shell uptime missing"
  pass=0
fi

if grep -q "shell: cap_ok" "$SERIAL_LOG"; then
  echo "PASS: shell cap"
else
  echo "FAIL: shell cap missing"
  pass=0
fi

if grep -q "shell: sysinfo_ok" "$SERIAL_LOG"; then
  echo "PASS: shell sysinfo"
else
  echo "FAIL: shell sysinfo missing"
  pass=0
fi

if grep -q "shell: clear_ok" "$SERIAL_LOG"; then
  echo "PASS: shell clear"
else
  echo "FAIL: shell clear missing"
  pass=0
fi

if grep -q "shell: mem_ok" "$SERIAL_LOG"; then
  echo "PASS: shell mem"
else
  echo "FAIL: shell mem missing"
  pass=0
fi

if grep -q "shell: pci_ok" "$SERIAL_LOG"; then
  echo "PASS: shell pci"
else
  echo "FAIL: shell pci missing"
  pass=0
fi

if grep -q "shell: ticks_ok" "$SERIAL_LOG"; then
  echo "PASS: shell ticks"
else
  echo "FAIL: shell ticks missing"
  pass=0
fi

if grep -q "shell: apic_ok" "$SERIAL_LOG"; then
  echo "PASS: shell apic"
else
  echo "FAIL: shell apic missing"
  pass=0
fi

if grep -q "shell: cr4_ok" "$SERIAL_LOG"; then
  echo "PASS: shell cr4"
else
  echo "FAIL: shell cr4 missing"
  pass=0
fi

if grep -q "shell: cr0_ok" "$SERIAL_LOG"; then
  echo "PASS: shell cr0"
else
  echo "FAIL: shell cr0 missing"
  pass=0
fi

if grep -q "shell: efer_ok" "$SERIAL_LOG"; then
  echo "PASS: shell efer"
else
  echo "FAIL: shell efer missing"
  pass=0
fi

if grep -q "shell: gdt_ok" "$SERIAL_LOG"; then
  echo "PASS: shell gdt"
else
  echo "FAIL: shell gdt missing"
  pass=0
fi

if grep -q "shell: idt_ok" "$SERIAL_LOG"; then
  echo "PASS: shell idt"
else
  echo "FAIL: shell idt missing"
  pass=0
fi

if grep -q "shell: leaves_ok" "$SERIAL_LOG"; then
  echo "PASS: shell leaves"
else
  echo "FAIL: shell leaves missing"
  pass=0
fi

if grep -q "shell: hv_ok" "$SERIAL_LOG"; then
  echo "PASS: shell hv"
else
  echo "FAIL: shell hv missing"
  pass=0
fi

if grep -qE "shell: interactive_(ok|idle)" "$SERIAL_LOG"; then
  echo "PASS: shell interactive poll"
else
  echo "FAIL: shell interactive poll missing"
  pass=0
fi

if grep -q "shell: prompt VALK>" "$SERIAL_LOG" && grep -q "shell: session_ok" "$SERIAL_LOG" && grep -q "shell: exit_ok" "$SERIAL_LOG"; then
  echo "PASS: shell interactive session"
else
  echo "FAIL: shell interactive session missing"
  pass=0
fi

if grep -q "shell: line_ok" "$SERIAL_LOG"; then
  echo "PASS: shell line editor"
else
  echo "FAIL: shell line editor missing"
  pass=0
fi

if [[ "$pass" -eq 1 ]]; then
  exit 0
fi

echo "FAIL: boot smoke incomplete (host stub via check-kernel-stub still available)"
exit 1
