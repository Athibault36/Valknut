//! Timestamp counter (RDTSC) for early timekeeping smoke.

use core::arch::x86_64::_rdtsc;
use core::sync::atomic::{AtomicU64, Ordering};

static TSC_PER_TICK: AtomicU64 = AtomicU64::new(0);

#[inline]
pub fn read() -> u64 {
    unsafe { _rdtsc() }
}

/// Wait for `n` PIT/soft ticks and compute average TSC delta per tick.
pub fn calibrate_against_ticks(n: u64) -> Option<u64> {
    if n == 0 {
        return None;
    }
    let t0 = crate::interrupt::ticks();
    let c0 = read();
    let mut spins = 0u32;
    while crate::interrupt::ticks().wrapping_sub(t0) < n {
        core::hint::spin_loop();
        spins = spins.wrapping_add(1);
        if spins > 50_000_000 {
            return None;
        }
    }
    let c1 = read();
    let dt = crate::interrupt::ticks().wrapping_sub(t0);
    if dt == 0 || c1 <= c0 {
        return None;
    }
    let per = (c1 - c0) / dt;
    TSC_PER_TICK.store(per, Ordering::Relaxed);
    Some(per)
}

pub fn tsc_per_tick() -> u64 {
    TSC_PER_TICK.load(Ordering::Relaxed)
}
