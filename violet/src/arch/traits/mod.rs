//SPDX-License-Identifier: MIT 
//SPDX-FileCopyrightText: 2025 Ryosuke Yamamoto <yama05rymy@gmail.com> 

//! Traits for architecture specific processing

pub mod context;
pub mod hypervisor;
pub mod mmu;
pub mod registers;

// Processor Core specific processing
pub trait TraitCpu {
    fn setup(&self);
    fn get_core() -> &'static Self where Self: Sized;
    fn get_mut_core() -> &'static mut Self where Self: Sized;
    fn set_container_id(&mut self, id: usize);
    fn get_container_id(&self) -> usize;
    fn set_vm_id(&mut self, vm_id: usize);
    fn get_vm_id(&self) -> usize;
}

// Architecture specific processing
pub trait TraitArch {
    fn get_cpuid() -> usize;
    fn wakeup(cpuid: usize);
    fn sleep();
    fn enable_vector(vecid: usize) -> Result<(), ()>;
    fn register_vector(vecid: usize, func: fn(regs: *mut usize)) -> Result<(), ()>;
    fn call_vector(vecid: usize, regs: *mut usize) -> Result<(), ()>;
    fn enable_interrupt();
    fn disable_interrupt();
    /// Disable interrupts on this hart and return whether they were enabled
    fn save_and_disable_interrupt() -> bool;
    /// Re-enable interrupts if `was_enabled`, the value save_and_disable_interrupt returned
    fn restore_interrupt(was_enabled: bool);
    fn ipi(core_id: usize);
}
