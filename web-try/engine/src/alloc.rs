//! `malloc` and its family for the C code of the grammars, on Rust's allocator (see `c/wchar.h`).
//!
//! The four names are visible from outside the module too. So none of them trusts a pointer: each live block
//! stands in a list with its layout, and an address that is not in it is neither read nor freed.

use std::alloc::{self, Layout};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ptr::null_mut;

/// The strictest alignment C expects.
const ALIGN: usize = 16;

thread_local! {
    static LIVE: RefCell<BTreeMap<usize, Layout>> = const { RefCell::new(BTreeMap::new()) };
}

/// A size C may ask for; an empty block still gets an address of its own.
fn layout(size: usize) -> Option<Layout> {
    Layout::from_size_align(size.max(1), ALIGN).ok()
}

fn noted(block: *mut u8, layout: Layout) -> *mut u8 {
    if !block.is_null() {
        LIVE.with_borrow_mut(|live| live.insert(block.addr(), layout));
    }
    block
}

pub fn give(size: usize) -> *mut u8 {
    // SAFETY: `layout` never gives an empty layout, the only condition of `alloc`.
    layout(size).map_or(null_mut(), |l| noted(unsafe { alloc::alloc(l) }, l))
}

pub fn give_zeroed(count: usize, size: usize) -> *mut u8 {
    let Some(l) = count.checked_mul(size).and_then(layout) else {
        return null_mut();
    };
    // SAFETY: as in `give`.
    noted(unsafe { alloc::alloc_zeroed(l) }, l)
}

/// As C's `realloc`; an address that is no live block gives null.
pub fn change(at: *mut u8, size: usize) -> *mut u8 {
    if at.is_null() {
        return give(size);
    }
    let Some(new) = layout(size) else {
        return null_mut();
    };
    let Some(old) = LIVE.with_borrow_mut(|live| live.remove(&at.addr())) else {
        return null_mut();
    };
    // SAFETY: `at` stood in the list, so it is a live block of this allocator made with `old`; the new size is
    // not zero, and `layout` has checked that it does not overflow with this alignment.
    let block = unsafe { alloc::realloc(at, old, new.size()) };
    if block.is_null() {
        noted(at, old); // the old block stays as it was
        return block;
    }
    noted(block, new)
}

/// As C's `free`; an address that is no live block is left alone.
pub fn take(at: *mut u8) {
    if let Some(old) = LIVE.with_borrow_mut(|live| live.remove(&at.addr())) {
        // SAFETY: `at` stood in the list, so it is a live block made with `old`, and it is in the list no more.
        unsafe { alloc::dealloc(at, old) }
    }
}

/// The names C calls. Only in the module for the browser: elsewhere the system has its own.
#[cfg(target_arch = "wasm32")]
mod names {
    // SAFETY (all four): the module has no other definition of the name that counts, since those of the C
    // library are weak (`c/wchar.h`), and the signature is C's.
    #[unsafe(no_mangle)]
    extern "C" fn malloc(size: usize) -> *mut u8 {
        super::give(size)
    }
    #[unsafe(no_mangle)]
    extern "C" fn calloc(count: usize, size: usize) -> *mut u8 {
        super::give_zeroed(count, size)
    }
    #[unsafe(no_mangle)]
    extern "C" fn realloc(at: *mut u8, size: usize) -> *mut u8 {
        super::change(at, size)
    }
    #[unsafe(no_mangle)]
    extern "C" fn free(at: *mut u8) {
        super::take(at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live() -> usize {
        LIVE.with_borrow(BTreeMap::len)
    }

    #[test]
    fn sizes_no_memory_has_give_null() {
        for size in [usize::MAX, usize::MAX - 8, isize::MAX as usize] {
            assert!(give(size).is_null());
        }
        assert!(give_zeroed(usize::MAX, 2).is_null());
        let block = give(8);
        assert!(change(block, usize::MAX).is_null());
        assert_eq!(live(), 1, "the block itself stays");
        take(block);
        assert_eq!(live(), 0);
    }

    #[test]
    fn addresses_that_are_no_block_are_left_alone() {
        let block = give(32);
        let mut own = [7_u8; 64];
        for wrong in [
            block.wrapping_add(16),
            own.as_mut_ptr(),
            null_mut(),
            std::ptr::without_provenance_mut(usize::MAX),
        ] {
            take(wrong);
            assert!(wrong.is_null() || change(wrong, 4).is_null());
        }
        assert_eq!((own, live()), ([7; 64], 1));
        take(block);
        take(block);
        assert_eq!(live(), 0);
    }

    #[test]
    fn an_empty_block_has_an_address_and_growing_keeps_the_bytes() {
        let empty = give(0);
        assert!(!empty.is_null());
        take(empty);
        let block = give_zeroed(4, 4);
        if block.is_null() {
            panic!("no memory for 16 bytes");
        }
        // SAFETY: not null, so a live block of 16 bytes.
        unsafe { block.add(3).write(9) };
        let grown = change(block, 4096);
        if grown.is_null() {
            panic!("no memory for 4096 bytes");
        }
        // SAFETY: not null, so a live block of 4096 bytes; the first 16 were written.
        let kept = unsafe { (grown.read(), grown.add(3).read()) };
        assert_eq!(kept, (0, 9));
        take(grown);
        assert_eq!(live(), 0);
    }
}
