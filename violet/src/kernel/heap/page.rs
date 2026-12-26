//SPDX-License-Identifier: MIT
//SPDX-FileCopyrightText: 2025 Ryosuke Yamamoto <yama05rymy@gmail.com>

//! Page allocator: serves allocations larger than the largest slab block

use alloc::alloc::Layout;
use core::ptr::null_mut;

pub const PAGE_SIZE: usize = 4096;
/// The bitmap is a single u64, so a region holds at most 64 pages
pub const MAX_NUM_OF_PAGES: usize = u64::BITS as usize;

/// Hands out runs of contiguous 4KiB pages from one region.
/// Bit i of `used` is set while page i is allocated.
pub struct PageAllocator {
    start_addr: usize,
    num_of_pages: usize,
    used: u64,
}

impl PageAllocator {
    pub const fn empty() -> PageAllocator {
        PageAllocator {
            start_addr: 0,
            num_of_pages: 0,
            used: 0,
        }
    }

    /// # Safety
    /// [start_addr, start_addr + size) must be memory that nothing else uses.
    pub unsafe fn new(start_addr: usize, size: usize) -> PageAllocator {
        assert!(
            start_addr % PAGE_SIZE == 0,
            "Start address should be page aligned"
        );
        let num_of_pages = size / PAGE_SIZE;
        assert!(
            num_of_pages <= MAX_NUM_OF_PAGES,
            "Page allocator region should be at most 64 pages"
        );
        PageAllocator {
            start_addr,
            num_of_pages,
            used: 0,
        }
    }

    /// Number of pages that hold the layout (0 for a zero-sized layout)
    pub fn pages_of(layout: &Layout) -> usize {
        (layout.size() + PAGE_SIZE - 1) / PAGE_SIZE
    }

    /// Bitmap of pages first..first + pages (1 <= pages, first + pages <= 64)
    fn run_mask(first: usize, pages: usize) -> u64 {
        (u64::MAX >> (MAX_NUM_OF_PAGES - pages)) << first
    }

    /// Returns null when no free run is large enough, like the slabs do
    pub fn allocate(&mut self, layout: Layout) -> *mut u8 {
        let pages = Self::pages_of(&layout);
        if pages == 0 || pages > self.num_of_pages {
            return null_mut();
        }
        // First fit: the region is a few pages, so a linear scan is enough
        for first in 0..=(self.num_of_pages - pages) {
            let addr = self.start_addr + first * PAGE_SIZE;
            let mask = Self::run_mask(first, pages);
            if addr % layout.align() == 0 && self.used & mask == 0 {
                self.used |= mask;
                return addr as *mut u8;
            }
        }
        null_mut()
    }

    /// # Safety
    /// ptr must come from allocate on this allocator with the same layout.
    pub unsafe fn deallocate(&mut self, ptr: *mut u8, layout: Layout) {
        let first = (ptr as usize - self.start_addr) / PAGE_SIZE;
        let mask = Self::run_mask(first, Self::pages_of(&layout));
        assert!(self.used & mask == mask, "Freeing pages that are not allocated");
        self.used &= !mask;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[repr(C, align(4096))]
    struct Region([u8; 4 * PAGE_SIZE]);
    static mut REGION: Region = Region([0; 4 * PAGE_SIZE]);

    fn region_addr() -> usize {
        unsafe { core::ptr::addr_of!(REGION) as usize }
    }

    #[test_case]
    fn test_page_allocator_first_fit_and_reuse() -> Result<(), &'static str> {
        let base = region_addr();
        let mut pages = unsafe { PageAllocator::new(base, 4 * PAGE_SIZE) };
        let two = Layout::from_size_align(2 * PAGE_SIZE, 8).unwrap();
        let one = Layout::from_size_align(PAGE_SIZE + 1, 8).unwrap();

        let a = pages.allocate(two);
        let b = pages.allocate(one); // 4097 bytes need 2 pages
        if a as usize != base || b as usize != base + 2 * PAGE_SIZE {
            return Err("Pages should be handed out first fit");
        }
        if !pages.allocate(one).is_null() {
            return Err("A full region should return null");
        }
        unsafe { pages.deallocate(a, two) };
        if pages.allocate(one) as usize != base {
            return Err("Freed pages should be reused");
        }
        Ok(())
    }

    #[test_case]
    fn test_page_allocator_alignment() -> Result<(), &'static str> {
        let base = region_addr();
        let mut pages = unsafe { PageAllocator::new(base, 4 * PAGE_SIZE) };
        let page = Layout::from_size_align(PAGE_SIZE, 8).unwrap();
        let aligned = Layout::from_size_align(2 * PAGE_SIZE, 2 * PAGE_SIZE).unwrap();

        // Page 0 is taken, so the 8KiB-aligned run starts at page 1 or 2, whichever is aligned
        let first = pages.allocate(page) as usize;
        let p = pages.allocate(aligned) as usize;
        if first != base || p == 0 || p % (2 * PAGE_SIZE) != 0 || p == base {
            return Err("Allocation should honor the layout alignment");
        }
        Ok(())
    }

    #[test_case]
    fn test_heap_serves_large_allocations() -> Result<(), &'static str> {
        // Goes through the global allocator, which used to panic above 4096 bytes
        let mut v = alloc::vec![0u8; 2 * PAGE_SIZE];
        v[2 * PAGE_SIZE - 1] = 1;
        if v.as_ptr() as usize % PAGE_SIZE != 0 || v.iter().map(|&b| b as usize).sum::<usize>() != 1 {
            return Err("Large allocation should be page backed and usable");
        }
        drop(v);
        let again = alloc::vec![0u8; 2 * PAGE_SIZE];
        if again.len() != 2 * PAGE_SIZE {
            return Err("Freed pages should be reusable");
        }
        Ok(())
    }
}
