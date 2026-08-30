//! Early kernel heap: BSS bump + simple LIFO free-list.

use core::ptr::addr_of_mut;

const ARENA_SIZE: usize = 64 * 1024;

#[repr(align(16))]
#[allow(dead_code)]
struct Arena([u8; ARENA_SIZE]);

static mut ARENA: Arena = Arena([0; ARENA_SIZE]);
static mut CURSOR: usize = 0;

#[repr(C)]
struct FreeNode {
    next: Option<*mut FreeNode>,
    size: usize,
}

static mut FREE_HEAD: Option<*mut FreeNode> = None;

/// Allocate `size` bytes aligned to `align` (power of two).
pub fn alloc(size: usize, align: usize) -> Option<*mut u8> {
    if size == 0 || align == 0 || !align.is_power_of_two() {
        return None;
    }
    let need = size.max(core::mem::size_of::<FreeNode>());
    unsafe {
        // Prefer free-list exact-or-larger first-fit (LIFO scan).
        let mut prev: Option<*mut FreeNode> = None;
        let mut cur = FREE_HEAD;
        while let Some(node) = cur {
            let n = &mut *node;
            if n.size >= need {
                let next = n.next;
                match prev {
                    Some(p) => (*p).next = next,
                    None => FREE_HEAD = next,
                }
                return Some(node as *mut u8);
            }
            prev = Some(node);
            cur = n.next;
        }

        let base = addr_of_mut!(ARENA).cast::<u8>() as usize;
        let abs = base + CURSOR;
        let aligned_abs = (abs + align - 1) & !(align - 1);
        let aligned = aligned_abs - base;
        let next = aligned.checked_add(need)?;
        if next > ARENA_SIZE {
            return None;
        }
        CURSOR = next;
        Some((base + aligned) as *mut u8)
    }
}

/// Return a block previously obtained from [`alloc`] to the free-list.
pub fn free(ptr: *mut u8, size: usize) {
    if ptr.is_null() || size == 0 {
        return;
    }
    let need = size.max(core::mem::size_of::<FreeNode>());
    unsafe {
        let node = ptr as *mut FreeNode;
        (*node).size = need;
        (*node).next = FREE_HEAD;
        FREE_HEAD = Some(node);
    }
}

pub fn used_bytes() -> usize {
    unsafe { CURSOR }
}

pub fn capacity_bytes() -> usize {
    ARENA_SIZE
}

pub fn free_bytes() -> usize {
    capacity_bytes().saturating_sub(used_bytes())
}

/// Alloc → free → alloc same size; expects LIFO reuse of the same pointer.
pub fn free_reuse_smoke() -> bool {
    let p = match alloc(32, 8) {
        Some(p) => p,
        None => return false,
    };
    unsafe {
        core::ptr::write_bytes(p, 0xAA, 32);
    }
    free(p, 32);
    let q = match alloc(32, 8) {
        Some(q) => q,
        None => return false,
    };
    q == p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bump_respects_alignment() {
        let p = alloc(8, 16).expect("arena");
        assert_eq!(p as usize % 16, 0);
        assert!(used_bytes() >= 8);
        assert_eq!(capacity_bytes(), 64 * 1024);
    }

    #[test]
    fn free_reuses_block() {
        assert!(free_reuse_smoke());
    }
}
