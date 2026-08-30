//! Host-side stub until Limine freestanding boot is exercised in QEMU.

fn main() {
    println!("{}", valknut_kernel::BOOT_BANNER);
}
