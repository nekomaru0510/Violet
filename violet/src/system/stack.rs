//SPDX-License-Identifier: MIT
//SPDX-FileCopyrightText: 2025 Ryosuke Yamamoto <yama05rymy@gmail.com>

//! Per-CPU stacks
//!
//! The project allocates them with `system_config!`, sized from its
//! SystemConfig. Each CPU has a kernel stack and a trap stack.

use crate::system::config::{get_num_of_cpus, get_stack_size};

extern "C" {
    /// Start address of the stacks (provided by linker script)
    static __STACK_START: u8;
}

/// Stacks of all CPUs: the kernel stacks, then the trap stacks
#[repr(C, align(4096))]
pub struct CpuStacks<const NUM_OF_CPUS: usize, const STACK_SIZE: usize> {
    kernel: [[u8; STACK_SIZE]; NUM_OF_CPUS],
    trap: [[u8; STACK_SIZE]; NUM_OF_CPUS],
}

impl<const NUM_OF_CPUS: usize, const STACK_SIZE: usize> CpuStacks<NUM_OF_CPUS, STACK_SIZE> {
    pub const fn new() -> Self {
        CpuStacks {
            kernel: [[0; STACK_SIZE]; NUM_OF_CPUS],
            trap: [[0; STACK_SIZE]; NUM_OF_CPUS],
        }
    }
}

/// Initial stack pointer (the top) of the trap stack of a CPU
/// * `cpu_id` - Physical CPU ID
pub fn trap_stack_top(cpu_id: usize) -> usize {
    let start = unsafe { &__STACK_START as *const u8 as usize };
    let size = get_stack_size();
    start + (get_num_of_cpus() + cpu_id + 1) * size
}
