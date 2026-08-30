//! Early physical frame tracking from boot memory map regions.

/// Maximum usable regions retained from the boot map (QEMU typically << this).
const MAX_REGIONS: usize = 64;

#[derive(Clone, Copy)]
struct Region {
    end: u64,
    cursor: u64,
}

/// Prefer usable RAM at/above 1 MiB for early allocations (keep low memory alone).
pub const LOW_MEMORY_CEILING: u64 = 0x10_0000;

/// One physical memory range from the bootloader (bytes).
#[derive(Clone, Copy)]
pub struct PhysRange {
    pub base: u64,
    pub length: u64,
}

impl PhysRange {
    /// Truncate or drop ranges that fall below `LOW_MEMORY_CEILING`.
    pub fn prefer_high(self) -> Option<Self> {
        let end = self.base.saturating_add(self.length);
        if end <= LOW_MEMORY_CEILING {
            return None;
        }
        let base = core::cmp::max(self.base, LOW_MEMORY_CEILING);
        let length = end - base;
        if length == 0 {
            None
        } else {
            Some(Self { base, length })
        }
    }
}

/// Bump allocator over usable physical regions (4 KiB frames).
pub struct FrameBump {
    regions: [Region; MAX_REGIONS],
    region_count: usize,
    usable_bytes: u64,
}

impl FrameBump {
    pub const fn empty() -> Self {
        Self {
            regions: [Region {
                end: 0,
                cursor: 0,
            }; MAX_REGIONS],
            region_count: 0,
            usable_bytes: 0,
        }
    }

    /// Build from usable physical ranges only (caller filters entry types).
    pub fn from_usable(ranges: &[PhysRange]) -> Self {
        let mut bump = Self::empty();
        for range in ranges {
            bump.usable_bytes = bump.usable_bytes.saturating_add(range.length);
            if bump.region_count >= MAX_REGIONS {
                continue;
            }
            let start = align_up(range.base, 4096);
            let end = align_down(range.base.saturating_add(range.length), 4096);
            if end <= start {
                continue;
            }
            bump.regions[bump.region_count] = Region {
                end,
                cursor: start,
            };
            bump.region_count += 1;
        }
        bump
    }

    pub fn usable_bytes(&self) -> u64 {
        self.usable_bytes
    }

    pub fn region_count(&self) -> usize {
        self.region_count
    }

    /// Allocate one 4 KiB physical frame, or `None` if exhausted / no regions.
    pub fn alloc_frame(&mut self) -> Option<u64> {
        self.alloc_contiguous(1)
    }

    /// Allocate `count` contiguous 4 KiB frames, or `None`.
    pub fn alloc_contiguous(&mut self, count: usize) -> Option<u64> {
        if count == 0 {
            return None;
        }
        let bytes = (count as u64).checked_mul(4096)?;
        for i in 0..self.region_count {
            let region = &mut self.regions[i];
            if region.cursor + bytes <= region.end {
                let frame = region.cursor;
                region.cursor += bytes;
                return Some(frame);
            }
        }
        None
    }
}

fn align_up(value: u64, align: u64) -> u64 {
    (value + align - 1) & !(align - 1)
}

fn align_down(value: u64, align: u64) -> u64 {
    value & !(align - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn align_helpers() {
        assert_eq!(align_up(0x1001, 4096), 0x2000);
        assert_eq!(align_down(0x1fff, 4096), 0x1000);
    }

    #[test]
    fn bump_allocates_sequential_frames() {
        let ranges = [PhysRange {
            base: 0x2000,
            length: 0x3000,
        }];
        let mut bump = FrameBump::from_usable(&ranges);
        assert_eq!(bump.usable_bytes(), 0x3000);
        assert_eq!(bump.alloc_frame(), Some(0x2000));
        assert_eq!(bump.alloc_frame(), Some(0x3000));
        assert_eq!(bump.alloc_frame(), Some(0x4000));
        assert_eq!(bump.alloc_frame(), None);
    }

    #[test]
    fn contiguous_frames() {
        let ranges = [PhysRange {
            base: 0x100000,
            length: 0x5000,
        }];
        let mut bump = FrameBump::from_usable(&ranges);
        assert_eq!(bump.alloc_contiguous(2), Some(0x100000));
        assert_eq!(bump.alloc_frame(), Some(0x102000));
    }

    #[test]
    fn prefer_high_truncates_low_memory() {
        let low = PhysRange {
            base: 0x60000,
            length: 0x3000,
        };
        assert!(low.prefer_high().is_none());

        let straddling = PhysRange {
            base: 0xF0000,
            length: 0x20000,
        };
        let high = straddling.prefer_high().unwrap();
        assert_eq!(high.base, 0x100000);
        assert_eq!(high.length, 0x10000);
    }
}
