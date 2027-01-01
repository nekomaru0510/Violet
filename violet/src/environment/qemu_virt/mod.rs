//SPDX-License-Identifier: MIT
//SPDX-FileCopyrightText: 2025 Ryosuke Yamamoto <yama05rymy@gmail.com>

//! QEMU virt board/environment specific constants

#[cfg(target_arch = "riscv64")]
mod riscv64 {
    use crate::arch::rv64::Rv64;
    use crate::arch::rv64::extension::hypervisor::Hext;
    pub type Arch = Rv64;
    pub type Hyp = Hext; // [todo fix] hypervisor extension is specified in Cargo.toml
    /// Root page table of a VM, allocated by system_config! in the project
    pub use crate::arch::rv64::mmu::RootPageTable;
    /// Page table below the root, allocated by system_config! in the project
    pub use crate::arch::rv64::mmu::PageTable;
}

#[cfg(target_arch = "riscv64")]
pub use riscv64::*;
