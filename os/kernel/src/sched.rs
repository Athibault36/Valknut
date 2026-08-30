//! Cooperative scheduler stubs with a minimal context switch.

#[cfg(target_os = "none")]
use core::arch::global_asm;
use core::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskKind {
    Idle,
    Init,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaskId(u64);

impl TaskId {
    pub const IDLE: Self = Self(0);
    pub const INIT: Self = Self(1);

    pub const fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Task {
    pub id: TaskId,
    pub kind: TaskKind,
}

/// Saved callee-saved GPRs + stack pointer for cooperative yield.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub r15: u64,
    pub r14: u64,
    pub r13: u64,
    pub r12: u64,
    pub rbx: u64,
    pub rbp: u64,
    pub rsp: u64,
}

impl Context {
    pub const fn zeroed() -> Self {
        Self {
            r15: 0,
            r14: 0,
            r13: 0,
            r12: 0,
            rbx: 0,
            rbp: 0,
            rsp: 0,
        }
    }
}

/// Fixed Month 1 roster until a real runqueue exists.
pub fn boot_tasks() -> [Task; 2] {
    [
        Task {
            id: TaskId::IDLE,
            kind: TaskKind::Idle,
        },
        Task {
            id: TaskId::INIT,
            kind: TaskKind::Init,
        },
    ]
}

pub fn kind_name(kind: TaskKind) -> &'static str {
    match kind {
        TaskKind::Idle => "idle",
        TaskKind::Init => "init",
    }
}

static SWITCH_COUNT: AtomicU64 = AtomicU64::new(0);

pub fn switch_count() -> u64 {
    SWITCH_COUNT.load(Ordering::Relaxed)
}

/// Cooperative switch: save `from`, restore `to`.
///
/// # Safety
/// Both contexts must describe valid stacks (freestanding / SysV only).
pub unsafe fn switch(from: *mut Context, to: *mut Context) {
    SWITCH_COUNT.fetch_add(1, Ordering::Relaxed);
    context_switch(from, to);
}

#[cfg(target_os = "none")]
global_asm!(
    ".global context_switch",
    "context_switch:",
    "mov [rdi + 0x00], r15",
    "mov [rdi + 0x08], r14",
    "mov [rdi + 0x10], r13",
    "mov [rdi + 0x18], r12",
    "mov [rdi + 0x20], rbx",
    "mov [rdi + 0x28], rbp",
    "mov [rdi + 0x30], rsp",
    "mov r15, [rsi + 0x00]",
    "mov r14, [rsi + 0x08]",
    "mov r13, [rsi + 0x10]",
    "mov r12, [rsi + 0x18]",
    "mov rbx, [rsi + 0x20]",
    "mov rbp, [rsi + 0x28]",
    "mov rsp, [rsi + 0x30]",
    "ret",
);

#[cfg(target_os = "none")]
unsafe extern "C" {
    fn context_switch(from: *mut Context, to: *mut Context);
}

#[cfg(not(target_os = "none"))]
unsafe fn context_switch(_from: *mut Context, _to: *mut Context) {}

/// Entry shim: r12 = arg, r13 = real entry `extern "C" fn(u64) -> !`.
#[cfg(target_os = "none")]
pub extern "C" fn task_entry_shim() -> ! {
    unsafe {
        core::arch::asm!("mov rdi, r12", "jmp r13", options(noreturn));
    }
}

#[cfg(not(target_os = "none"))]
pub extern "C" fn task_entry_shim() -> ! {
    loop {}
}

/// Prepare context so first switch runs `entry(arg)`.
///
/// # Safety
/// `stack_top` must be a mapped, writable stack end (one past last byte).
pub unsafe fn make_task_context(stack_top: u64, entry: extern "C" fn(u64) -> !, arg: u64) -> Context {
    let mut ctx = Context::zeroed();
    let sp = (stack_top & !0xfu64) - 8;
    (sp as *mut u64).write(task_entry_shim as usize as u64);
    ctx.rsp = sp;
    ctx.r12 = arg;
    ctx.r13 = entry as usize as u64;
    ctx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boot_roster() {
        let tasks = boot_tasks();
        assert_eq!(tasks[0].id, TaskId::IDLE);
        assert_eq!(tasks[1].kind, TaskKind::Init);
        assert_eq!(kind_name(TaskKind::Idle), "idle");
    }

    #[test]
    fn context_size() {
        assert_eq!(core::mem::size_of::<Context>(), 56);
    }
}
