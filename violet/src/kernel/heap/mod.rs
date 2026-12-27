//SPDX-License-Identifier: MIT 
//SPDX-FileCopyrightText: 2025 Ryosuke Yamamoto <yama05rymy@gmail.com> 

//! Heap Allocator

pub mod page;
pub mod slab;

extern crate alloc;
use alloc::alloc::{GlobalAlloc, Layout};
use slab::SlabAllocator;
use crate::utils::sync::IrqMutex;

#[global_allocator]
static ALLOCATOR: HeapOperator = HeapOperator::new();

// Initial heap
// Initial heap used by the kernel of the root container at initialization.
// Every hart allocates from it, and trap handlers may allocate too, so the
// lock also keeps interrupts off while it is held.
pub static HEAP: IrqMutex<SlabAllocator> = IrqMutex::new(SlabAllocator::empty());

pub fn init_allocater(start: usize, end: usize) {
    *HEAP.lock() = unsafe { SlabAllocator::new(start, end - start) };
}

// Select the heap to use by referring to the container when acquiring and releasing the heap
pub struct HeapOperator {}

impl HeapOperator {
    pub const fn new() -> HeapOperator {
        HeapOperator {}
    }
}

unsafe impl GlobalAlloc for HeapOperator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        HEAP.lock().allocate(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        HEAP.lock().deallocate(ptr, layout);
    }
}

// Trait for heap allocator
pub trait TraitHeap {
    fn allocate(&mut self, layout: Layout) -> *mut u8;
    unsafe fn deallocate(&mut self, ptr: *mut u8, layout: Layout);
}

#[alloc_error_handler]
fn on_oom(_layout: Layout) -> ! {
    panic!("Alloc Error !");
}
