//SPDX-License-Identifier: MIT 
//SPDX-FileCopyrightText: 2025 Ryosuke Yamamoto <yama05rymy@gmail.com> 

//! VirtualMachine module provides core virtualization features for the Violet hypervisor.

use alloc::sync::Arc;
use alloc::vec::Vec;

pub mod vcpu;
pub mod vdev;
pub mod vmem;
pub mod trap;
pub mod trap_dispatcher;

use vcpu::VirtualCpuMap;
use vdev::VirtualDevMap;
use vmem::VirtualMemoryMap;
use trap::TrapMap;

use crate::arch::rv64::mmu::get_new_root_page_table_addr_x4;
use crate::arch::rv64::PagingMode;
use crate::arch::traits::hypervisor::HypervisorT;
use crate::arch::traits::context::TraitContext;
use crate::arch::traits::mmu::PageEntryAttribute;
use crate::arch::traits::TraitCpu;
use crate::environment::Arch;
use crate::environment::Hyp;
use crate::utils::sync::RwLock;

/// VirtualMachine represents a single virtual machine instance.
///
/// With SMP guests, several pCPUs work on the same VirtualMachine at once,
/// so each map is behind its own RwLock.
pub struct VirtualMachine {
    /// Virtual CPU map for this VM
    pub cpu: RwLock<VirtualCpuMap>,
    /// Virtual memory map for this VM
    pub mem: RwLock<VirtualMemoryMap>,
    /// Virtual device map for this VM
    pub dev: RwLock<VirtualDevMap>,
    /// Trap handler map for this VM
    pub trap: RwLock<TrapMap>,
    /// Root page table (Sv48x4) shared by all vCPUs of this VM
    pub root_table: RwLock<Option<usize>>,
    /// Virtual machine ID
    pub vm_id: usize,
}

impl VirtualMachine {
    /// Create a new VirtualMachine instance with the given VM ID.
    pub fn new(vm_id: usize) -> VirtualMachine {
        VirtualMachine {
            cpu: RwLock::new(VirtualCpuMap::new()),
            mem: RwLock::new(VirtualMemoryMap::new()),
            dev: RwLock::new(VirtualDevMap::new()),
            trap: RwLock::new(TrapMap::new()),
            root_table: RwLock::new(None),
            vm_id,
        }
    }

    /// Reset the virtual machine (default setup before guest boot).
    pub fn reset(&self) {
        // Default setup before guest boot
        Hyp::init();
        Hyp::reset();
    }

    /// Run the virtual machine (jump to the current vCPU context).
    ///
    /// The context is copied out of the lock before jumping, because the
    /// jump does not return and the lock would never be released.
    /// Panics if no vCPU context is set for the current pCPU.
    pub fn run(&self) {
        // Set the VM ID to the current CPU before running
        Arch::get_mut_core().set_vm_id(self.vm_id);
        let vcpuid = self.cpu.read().get_vcpuid();
        let context = match self.cpu.read().get(vcpuid) {
            None => None,
            Some(v) => Some(v.context.clone()),
        };
        match context {
            None => {
                // If no context is set, we cannot run the VM
                panic!("No context set for vcpu {}", vcpuid);
            }
            Some(ctx) => ctx.jump(),
        }
    }

    /// Enable MMU for the virtual machine.
    ///
    /// The root page table is allocated on the first call and reused by the
    /// other vCPUs of this VM.
    pub fn mmu_enable(&self) {
        let mut root_table = self.root_table.write();
        if root_table.is_none() {
            *root_table = Some(get_new_root_page_table_addr_x4());
        }
        Hyp::set_table_addr(root_table.unwrap());
        Hyp::set_paging_mode(PagingMode::Sv48x4);
    }

    /// Map a guest physical page to the host address space.
    ///
    /// Only addresses in a registered region are mapped. Passthrough (1:1)
    /// regions must be registered explicitly, e.g. `mem.register(x, x, size)`.
    ///
    /// * `guest_paddr` - Guest physical address to map
    pub fn map_guest_page(&self, guest_paddr: usize) -> Result<(), &'static str> {
        match self.mem.read().get(guest_paddr) {
            None => {
                // Pass through addresses that are not set (Disabled now)
                // [todo fix] fix size 0x1000
                // Hyp::map_vaddr(guest_paddr, guest_paddr, 0x1000);
                Err("Invalid guest physical address")
            }
            Some(m) => {
                match m.get_paddr(guest_paddr) {
                    None => {Ok(())}
                    Some(r) => {
                        // [todo fix] fix size 0x1000
                        Hyp::map_vaddr(r, guest_paddr, 0x1000);
                        Ok(())
                    }
                }
            }
        }
    }

    /// Set an attribute of the guest page that holds guest_paddr.
    pub fn set_guest_page_attribute(&self, guest_paddr: usize, attr: PageEntryAttribute) {
        Hyp::set_attribute(guest_paddr, attr);
    }

    /// Set several attributes of the guest page that holds guest_paddr at once.
    pub fn set_guest_page_attributes(&self, guest_paddr: usize, attrs: &[PageEntryAttribute]) {
        Hyp::set_attributes(guest_paddr, attrs);
    }

    /// Return the ID of the physical CPU running the given vCPU,
    /// or usize::MAX if the vCPU is not assigned.
    pub fn get_pcpuid(&self, vcpuid: usize) -> usize {
        self.cpu.read().get_pcpuid(vcpuid)
    }

    /// Return (hart_mask, hart_mask_base) of the physical harts from the
    /// guest's (vhart_mask, vhart_mask_base) of an SBI call.
    // [todo fix] limited CPU nums to usize::MAX + usize::BITS
    pub fn vhart_mask_to_hart_mask(&self, vhart_mask: usize, vhart_mask_base: usize) -> (usize, usize) {
        if vhart_mask_base == usize::MAX {
            return (0, usize::MAX);
        }
        let mut hart_mask: usize = 0;
        let vhart_mask = vhart_mask << vhart_mask_base;

        for i in 0..self.cpu.read().get_vcpu_count() {
            if (vhart_mask & (1 << i)) > 0 {
                hart_mask |= 1 << self.get_pcpuid(i);
            }
        }
        (hart_mask, 0)
    }
}

/* Virtual Machine Table */
/// VirtualMachineTable manages all virtual machines.
///
/// Which VM a pCPU runs is held only by the pCPU itself (Rv64::vm_id,
/// reached through sscratch), not by this table.
static mut VIRTUAL_MACHINE_TABLE: RwLock<VirtualMachineTable> = RwLock::new(VirtualMachineTable::new());

/// Shared reference to a virtual machine.
pub type VirtualMachineRef = Arc<VirtualMachine>;

struct VirtualMachineTable {
    /// List of all virtual machines
    vms: Vec<VirtualMachineRef>,
}

impl VirtualMachineTable {
    /// Create a new VirtualMachineTable instance.
    pub const fn new() -> Self {
        VirtualMachineTable {
            vms: Vec::new(),
        }
    }

    /// Create a new virtual machine and return its ID.
    pub fn create(&mut self) -> usize {
        let id: usize = self.vms.len();
        self.vms.push(Arc::new(VirtualMachine::new(id)));
        id
    }

    /// Get a shared reference to a virtual machine by ID.
    ///
    /// * `id` - Virtual machine ID
    pub fn get(&self, id: usize) -> VirtualMachineRef {
        self.vms[id].clone()
    }

    /// Get the current virtual machine ID for the running CPU.
    ///
    /// Returns the VM ID mapped to the current physical CPU core.
    pub fn current_id(&self) -> usize {
        current_vm_id()
    }

    /// Check if at least one virtual machine is ready.
    pub fn is_ready(&self) -> bool {
        if self.vms.len() == 0 {
            false
        } else {
            true
        }
    }
}

/* IF function */
/// Create a new virtual machine, assign it to the calling CPU and return its ID.
pub fn create_virtual_machine() -> usize {
    let id = unsafe { VIRTUAL_MACHINE_TABLE.write().create() };
    set_current_vm_id(id);
    id
}

/// Get a shared reference to the current virtual machine.
pub fn get_virtual_machine() -> VirtualMachineRef {
    let vm_id = current_vm_id();
    unsafe { VIRTUAL_MACHINE_TABLE.read().get(vm_id) }
}

/// Get the current virtual machine ID for the running CPU.
pub fn current_vm_id() -> usize {
    Arch::get_core().get_vm_id()
}

/// Set the current virtual machine ID for the running CPU.
///
/// # Arguments
/// * `vm_id` - Virtual machine ID to assign to the current physical CPU core
pub fn set_current_vm_id(vm_id: usize) {
    Arch::get_mut_core().set_vm_id(vm_id);
}

/// Check if at least one virtual machine is ready.
pub fn is_ready_virtual_machine() -> bool {
    unsafe { VIRTUAL_MACHINE_TABLE.read().is_ready() }
}

/// Get a shared reference to a virtual machine by its ID.
pub fn get_virtual_machine_by_id(id: usize) -> VirtualMachineRef {
    unsafe { VIRTUAL_MACHINE_TABLE.read().get(id) }
}

/// Get the number of registered virtual machines.
pub fn get_virtual_machine_count() -> usize {
    unsafe { VIRTUAL_MACHINE_TABLE.read().vms.len() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test VirtualMachine::new() creates a VM with empty maps
    #[test_case]
    fn test_vm_new() -> Result<(), &'static str> {
        let vm = VirtualMachine::new(0);
        // Check that maps are initialized (not None)
        if vm.cpu.read().len() != 0 {
            return Err("test_vm_new: cpu map should be empty");
        }
        if vm.mem.read().len() != 0 {
            return Err("test_vm_new: mem map should be empty");
        }
        if vm.dev.read().len() != 0 {
            return Err("test_vm_new: dev map should be empty");
        }
        if vm.vm_id != 0 {
            return Err("test_vm_new: vm_id should be 0");
        }
        Ok(())
    }

    /// Test VirtualMachineTable::create() and get()
    #[test_case]
    fn test_vm_table_create_and_get() -> Result<(), &'static str> {
        unsafe {
            let id = VIRTUAL_MACHINE_TABLE.write().create();
            let vm = VIRTUAL_MACHINE_TABLE.read().get(id);
            if id != 0 {
                return Err("test_vm_table_create_and_get: first VM id should be 0");
            }
            if vm.cpu.read().len() != 0 {
                return Err("test_vm_table_create_and_get: cpu map should be empty");
            }
            if vm.vm_id != id {
                return Err("test_vm_table_create_and_get: vm_id should match id");
            }
        }
        Ok(())
    }

    /// Test VirtualMachineTable::is_ready()
    #[test_case]
    fn test_vm_table_is_ready() -> Result<(), &'static str> {
        unsafe {
            // After creation, should be ready
            VIRTUAL_MACHINE_TABLE.write().create();
            if !VIRTUAL_MACHINE_TABLE.read().is_ready() {
                return Err("test_vm_table_is_ready: should be ready after create");
            }
        }
        Ok(())
    }

    /// Test VirtualMachineTable::get() with invalid id (should panic or be undefined)
    #[test_case]
    fn test_vm_table_invalid_get() -> Result<(), &'static str> {
        // In no_std, panic cannot be caught, so just document as should panic
        // unsafe { VIRTUAL_MACHINE_TABLE.get(9999); }
        Ok(())
    }

    /// Test VirtualMachine::reset() does not panic
    #[test_case]
    fn test_vm_reset() -> Result<(), &'static str> {
        let vm = VirtualMachine::new(0);
        vm.reset();
        Ok(())
    }

    /// Test VirtualMachine::mmu_enable() does not panic
    #[test_case]
    fn test_vm_mmu_enable() -> Result<(), &'static str> {
        let vm = VirtualMachine::new(0);
        vm.mmu_enable();
        Ok(())
    }

    /// Test VirtualMachine::map_guest_page() with unmapped address
    #[test_case]
    fn test_vm_map_guest_page_unmapped() -> Result<(), &'static str> {
        let vm = VirtualMachine::new(0);
        // An unregistered address is no longer identity-mapped
        match vm.map_guest_page(0xdeadbeef) {
            Err(_) => Ok(()),
            Ok(()) => Err("test_vm_map_guest_page_unmapped: unregistered address should fail"),
        }
    }

    /// Test VirtualMachine::map_guest_page() with mapped address
    #[test_case]
    fn test_vm_map_guest_page_mapped() -> Result<(), &'static str> {
        let vm = VirtualMachine::new(0);
        vm.mem.write().register(0x1000, 0x2000, 0x1000);
        vm.map_guest_page(0x1000)
    }

    /// Test VirtualMachineTable::current_id() returns 0 for default
    #[test_case]
    fn test_vm_table_current_id() -> Result<(), &'static str> {
        unsafe {
            let id = VIRTUAL_MACHINE_TABLE.read().current_id();
            if id != 0 {
                return Err("test_vm_table_current_id: default current_id should be 0");
            }
        }
        Ok(())
    }
}
