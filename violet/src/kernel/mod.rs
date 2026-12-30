//SPDX-License-Identifier: MIT 
//SPDX-FileCopyrightText: 2025 Ryosuke Yamamoto <yama05rymy@gmail.com> 

//! Kernel

pub mod dispatcher;
pub mod heap;
pub mod init_calls;
mod panic;
pub mod sched;
pub mod syscall;
pub mod task;
pub mod traits;

use crate::system::container::{get_container, get_mut_container};

use dispatcher::minimal_dispatcher::MinimalDispatcher;
use sched::fifo::FifoScheduler;
use task::Task;
use crate::environment::Arch;
use crate::system::config::get_num_of_cpus;
use crate::arch::traits::TraitArch;

use traits::dispatcher::TraitDispatcher;
use traits::sched::TraitSched;

use crate::arch::rv64::instruction::Instruction; // [todo delete]


fn idle_core() {
    Instruction::wfi();
}

extern crate alloc;
use heap::{TraitHeap, HEAP};
use crate::utils::sync::IrqMutex;

use alloc::vec::Vec;

pub struct Kernel {
    heap: &'static IrqMutex<dyn TraitHeap + Send>,
    /// Scheduler of each pCPU, indexed by the physical CPU ID
    schedulers: Vec<FifoScheduler<Task>>,
    /// Dispatcher of each pCPU, indexed by the physical CPU ID
    dispatchers: Vec<MinimalDispatcher>,
}

impl Kernel {
    pub fn new(heap: &'static IrqMutex<dyn TraitHeap + Send>) -> Self {
        let num_of_cpus = get_num_of_cpus();
        Kernel {
            heap,
            schedulers: (0..num_of_cpus).map(|_| FifoScheduler::new()).collect(),
            dispatchers: (0..num_of_cpus).map(|_| MinimalDispatcher::new()).collect(),
        }
    }

    /// Register a task to the scheduler of a pCPU
    /// * `cpu_id` - Physical CPU ID that runs the task
    /// * `task` - Task to register
    pub fn register_task(&mut self, cpu_id: usize, task: Task) {
        self.schedulers[cpu_id].register(task);
    }

    pub fn create_custom_kernel(container_id: usize) -> Self {
        Kernel::new(&HEAP)
    }

    pub fn run(&self) {
        main_loop(Arch::get_cpuid());
    }

    pub fn entry(&self) {
        main_loop(Arch::get_cpuid());
    }
}

pub fn get_kernel() -> &'static Kernel {
    &get_container().kernel
}

pub fn get_mut_kernel() -> &'static mut Kernel {
    &mut get_mut_container().kernel
}

pub fn main_loop(cpu_id: usize) {
    loop {
        let task = get_mut_kernel().schedulers[cpu_id].next();
        match task {
            None => (), //idle_core(),
            Some(t) => {
                get_kernel().dispatchers[cpu_id].dispatch(&t);
            }
        }
    }
}
