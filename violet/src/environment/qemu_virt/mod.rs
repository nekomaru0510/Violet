//SPDX-License-Identifier: MIT
//SPDX-FileCopyrightText: 2025 Ryosuke Yamamoto <yama05rymy@gmail.com>

//! QEMU virt board/environment specific constants

/// Per-core stack size; must match __STACK_SHIFT in config/ld/base.ld and the
/// shift in arch/rv64/boot.rs
pub const STACK_SIZE: usize = 0x8000;

/// Number of harts; sizes the per-hart pools (e.g. the Sv48x4 root page tables)
pub const NUM_OF_CPUS: usize = 2;

#[cfg(target_arch = "riscv64")]
mod riscv64 {
    use crate::arch::rv64::Rv64;
    use crate::arch::rv64::extension::hypervisor::Hext;
    pub type Arch = Rv64;
    pub type Hyp = Hext; // [todo fix] hypervisor extension is specified in Cargo.toml
}

#[cfg(target_arch = "riscv64")]
pub use riscv64::*;
