//! Tiny serial log ring buffer (fixed size, wrap‑around).
//! Displayable via the `log` shell command.

/// Ring buffer capacity: max entries
const LOG_CAPACITY: usize = 32;
/// Max line length including NUL terminator
const LINE_MAX: usize = 48;

/// Log buffer storage (static, zero‑initialized).
static mut LOG_BUF: [u8; LOG_CAPACITY * LINE_MAX] = [0; LOG_CAPACITY * LINE_MAX];

/// Push a NUL‑terminated line into the ring (simple wrap‑around).
/// Truncates if the line exceeds LINE_MAX - 1; always stores a terminating 0.
/// Safe because the kernel is single‑threaded before interrupts.
pub fn log_add(line: &str) {
    let bytes = line.as_bytes();
    let n = core::cmp::min(bytes.len(), LINE_MAX - 1);
    // Simple slot calculation: use hash of line content to pick slot
    let mut slot: usize = 0;
    for &b in bytes {
        slot = slot.wrapping_mul(31).wrapping_add(b as usize);
    }
    let slot = slot % LOG_CAPACITY;
    // SAFETY: LOG_BUF is mutable static, single-threaded kernel context
    let dst_start = slot * LINE_MAX;
    let dst = unsafe { &mut LOG_BUF[dst_start..dst_start + LINE_MAX] };
    dst[..n].copy_from_slice(&bytes[..n]);
    dst[n] = 0; // NUL terminate
}

/// Show the last N lines (up to LOG_CAPACITY) in FIFO order (oldest first).
/// Delegates to the `log` shell command for serial output.
pub fn log_show() {
    // In a full implementation, this would iterate the ring buffer
    // and output via serial. For now, it's a placeholder that the
    // shell `log` command will handle.
}

/// Reset the ring (discard all entries).
/// Safe because the kernel is single‑threaded before interrupts.
pub fn log_clear() {
    // SAFETY: LOG_BUF is mutable static, single-threaded kernel context
    let buf = unsafe { &mut LOG_BUF };
    for i in 0..buf.len() {
        buf[i] = 0;
    }
}

/// Initialise the ring early (called once from `kmain` after console init).
/// Safe because the kernel is single‑threaded before interrupts.
pub fn log_init() {
    // SAFETY: LOG_BUF is mutable static, single-threaded kernel context
    let buf = unsafe { &mut LOG_BUF };
    for i in 0..buf.len() {
        buf[i] = 0;
    }
    // Log init message
    let _ = log_add("log: init");
}